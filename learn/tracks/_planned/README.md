# Build projects (planned)

Koans teach one feature at a time and Exercism gives classic problems. A build project is the
third kind of track: one real program, grown over five or six stages, in the domain these
languages are used for here (verification, simulation, hardware tooling).

The tracks in this folder are outlines: a plan and the README of every stage. `learn` skips
folders whose name starts with `_`, so nothing here shows up in `learn list` until a project is
built out (starter code, tests, reference solution) and moved up to `learn/tracks/<slug>/`.

| track | builds | stages |
|---|---|---|
| [cpp-verilator](cpp-verilator/PLAN.md) | a Verilator testbench in modern C++: a templated reference model, a C++ testbench, a scoreboard, constrained random with coverage, DPI-C both ways, a fixed-point systolic array | 6 |
| [rust-waves](rust-waves/PLAN.md) | `waves`, a waveform query tool: a zero-copy VCD lexer and parser, four-state values, a query language, a CLI, then gigabyte-sized dumps | 6 |
| [haskell-lang](haskell-lang/PLAN.md) | a small programming language, from tokens to a REPL: currying and folds, data types, a parser library from scratch, monads and State, transformers, closures and laziness, your own QuickCheck | 6 |

## How a project track works

- **One project that grows.** The workspace is one directory, `~/learn/workspace/<track>/`, laid out
  like a real repository (`src/`, `tests/`, a build file). Each stage adds its tests and sometimes a
  starter file; it never overwrites a file you wrote.
- **Every check runs every stage so far.** `learn check` in stage 4 runs the tests of stages 1 to 4,
  as CI would: a change that breaks stage 2 fails stage 4.
- **Catch up from the reference.** Stuck, or want to skip ahead? `learn solution` shows the
  reference for the current stage, and starting a stage can take the reference code of the stages
  before it instead of yours.
- **Real tools.** You build and run it by hand with the project's own tools (CMake and Verilator,
  Cargo, Cabal or GHC) as well as through `learn check`, and each README says how.
- **Offline.** Everything builds from what `install.sh` and `learn/fetch.sh` install; a library
  that isn't installed is either written as part of the project or pinned and fetched.

## The stage README

Every stage README has these sections, in this order. They answer three questions the koan READMEs
leave open: what is this for, what exactly do I write, and where do I go next.

1. **Title and one-line outcome**: `# Stage N · <title>`, then what works at the end of the stage.
2. **Where this shows up for real**: the problem in real verification or tooling work, why the
   design is what it is, and what goes wrong without it. Prose, not bullets.
3. **What you'll learn**: the concepts, each with one line on why it matters.
4. **Concepts, worked through**: each new concept explained in prose with a small complete example
   on *different* code than the task (it compiles and runs as shown), and its gotchas. A table only
   as a summary after the prose.
5. **Your task**: the files you edit and the ones you don't; the exact interface (signatures,
   ports, module names) in a code block; the behaviour as numbered rules with edge cases; one
   concrete example (input and output, or a cycle-by-cycle trace).
6. **What the checks test**: a list, one bullet per check (`- **name**: what it verifies. A
   failure usually means …`). Notes that the earlier stages' checks run too.
7. **Run it by hand**: the build and run commands without `learn`, and how to look at the result
   (a waveform in a viewer, the binary's output, a REPL).
8. **When it goes wrong**: the failure modes this stage tends to hit, and the nvim keys that find
   them (`K`, `grd`, `]d`, `<leader>db`).
9. **Go deeper**: exact offline doc pages (paths under `~/learn/docs`, `learn docs <lang>`), files in
   real code to read (fetched under `~/learn/projects`) with what to look for, and two or three
   unchecked stretch goals.

### Written for a narrow pane

The README opens beside the code, so it is often a third or a quarter of the screen, and a sixth
with Claude open too: write for 60 columns, readable at 40. Prose soft-wraps; nothing else does.

- **Tables only for short lookups**: two columns, every row under 60 characters (a key and a few
  words). Anything with a sentence in it is a list instead: `- **term**: explanation`.
- **Code blocks under 60 columns**: break long signatures, commands and paths across lines.
- **Short paragraphs**, one idea each, no hard wrapping. Long paths and commands go on their own
  line in a code block, never inside a sentence or a table cell.
- **Short headings**: under 40 characters.

Each stage also has an `exercise.json` (title, difficulty, XP, concepts, the files the stage adds,
`"status": "planned"`). Hints, starter code, tests and the reference solution come with the build-out.
