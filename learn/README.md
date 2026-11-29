# learn

A gamified, offline trainer: koans, Exercism tracks, shell puzzles and HDL exercises with
stars, XP, levels and streaks, driven from the terminal (`learn`) or nvim (`<leader>l`).
**Start with [ROADMAP.md](./ROADMAP.md).**

```
learn/
├── fetch.sh            downloads Exercism tracks, example projects, offline docs → ~/learn
├── ROADMAP.md          where to start, per language
├── learnlib/           the CLI (Python 3 stdlib only); bin/learn is the entry point
├── tests/              unit + end-to-end tests (CLI on the shell track, learn.lua in headless nvim):
│                       python3 -m unittest discover -s learn/tests -t learn
│                       (fixtures/mini-project: a tiny project track that needs only bash)
├── tracks/<track>/     custom tracks in the shared format (below), project tracks among them
├── PROJECT-TRACKS.md   the contract for project tracks
│   └── _tools/         genkoans.py + defs/: koans are generated from one source per language
└── projects/<lang>.md  reading quests for the example projects
```

Data lives outside the repo in `~/learn` (override with `LEARN_HOME`): `vendor/` (Exercism),
`projects/`, `docs/`, `workspace/<track>/<slug>/` (your solutions; a project track has one
`workspace/<track>/`), `progress.json`, `.venv/`. `LEARN_TRACKS_DIR` loads tracks from another
folder than `learn/tracks` (a track in progress, a test fixture).

## Track format

```
tracks/<track>/track.json        {"name", "slug", "language", "description", "order": ["01-x", ...]}
tracks/<track>/<NN-slug>/
  exercise.json                  {"title", "difficulty": 1-5, "xp", "concepts": [...],
                                  "files": [learner-editable files], "open": "<main file>",
                                  "check": "check.sh", "par": <optional golf chars>, "hints": [...],
                                  "support": [optional read-only files, e.g. Cargo.toml + tests]}
  README.md                      the task
  check.sh                       cwd = workspace; env LEARN_EXERCISE_DIR, LEARN_WORKSPACE, LEARN_HOME,
                                 NO_COLOR when learn's own output is plain; exit 0 = pass,
                                 127 = a tool it needs is missing (reported, not counted as an attempt)
  data/                          optional read-only inputs ($LEARN_EXERCISE_DIR/data)
  solution/                      optional reference, shown only after a pass or `learn giveup`
```

Directories starting with `_` (shared checker libraries, tooling) are ignored by the loader.
Koans: edit `tracks/_tools/defs/<lang>_koans.py`, then
`python3 tracks/_tools/genkoans.py tracks/_tools/defs/<lang>_koans.py tracks/<lang>-koans`.
Every starter must fail its check and every `solution/` must pass it. `tracks/_tools/verify.py <track>`
proves that for any track through the real CLI (`learn start`, `learn check`, the recorded score) in a
throwaway LEARN_HOME; CI runs it for the tracks whose toolchain installs cheaply. Some tracks add their
own `_verify.sh` with stricter, track-specific rules (clippy-clean Rust, lint-free SystemVerilog, golf par).

`learn check` reads the files on disk. It warns when Vim/Neovim holds unsaved edits to them (from the
swap file) and doesn't count a check of unsaved or untouched starter files as an attempt.

`support` files are refreshed into the workspace on every `learn start`/`learn check` (written only when
they changed) but never opened for editing: project files a language server needs, or tests the learner
may read and run. Checkers should still use the pristine copies in `$LEARN_EXERCISE_DIR`.

## Project tracks

A track with `"kind": "project"` in track.json grows one program: its exercises are stages, and
all of them share one workspace, `workspace/<track>/`. [PROJECT-TRACKS.md](./PROJECT-TRACKS.md)
is the contract (layout, the workspace, the checks' environment, verification). In short:

- Starting stage N copies the learner files of stages 1..N that are missing, refreshes their
  support files, and writes stage N's README as `README.md` and every stage so far under `docs/`.
- `learn check` runs stage N's `check.sh` from the workspace with `LEARN_STAGE=N` and
  `LEARN_TRACK_DIR`; it runs the checks of stages 1..N. Stage N+1 opens when N passes or is given up.
- `learn solution` shows the files the stage adds or changes; `learn catchup` (`<leader>lC`)
  backs your files up under `.learn/backup/`, copies in the stage's reference and gives the stage
  up (★ at most), so the next one starts from working code.
- `learn reset <track>/<stage>` clears that stage's progress and keeps the code;
  `learn reset <track>` deletes the project's workspace and every stage's progress.
- `learn list`, the dashboard and `<leader>ll` show where you are: `stage 2/6`.
