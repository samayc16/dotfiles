# Haskell build: a small language

## What gets built and why

You build **Mini**, a small expression-and-statement language, from the characters of a source file up to an interactive REPL.

- Stage 1 turns text into located tokens.
- Stage 2 adds the syntax tree, a pure evaluator and a pretty-printer.
- Stage 3 parses with combinators you write yourself.
- Stage 4 adds statements, variables and loops.
- Stage 5 wraps everything in a REPL that loads files and reports errors with line, column and a caret.
- Stage 6 adds first-class functions and recursion, then checks the whole front end with a property tester you write: `parse (pretty e) == Right e` for thousands of random programs.

By the end it looks like this:

```
mini> def fact n = if n < 1 then 1 else n * fact (n - 1)
mini> let twice = \f x -> f (f x) in twice fact 3
720
mini> :load examples/bad.mini
42
examples/bad.mini:3:1: division by zero
  var y = x / (x - 6);
  ^
```

Language implementations are where Haskell's paradigm is the natural tool rather than a style choice. A syntax tree is an algebraic data type, and every pass over it is a function defined by pattern matching that the compiler checks for missing cases. Failure is a value (`Either`), so an evaluator can't forget an error path.

A parser is a value too. Small parsers combine into bigger ones through `Functor`, `Applicative`, `Alternative` and `Monad`: the same four classes the learner met in the koans, now doing real work.

The interpreter's effects (variables, output, a step budget, configuration, errors) are written down in its type as `State`, `Reader` and `Except`. The learner writes each one by hand first, then replaces it with the mtl version once they know what it does. Laziness pays off in stage 6: a recursive closure is an environment that contains itself, built in one `let`.

Production tools are built from the same pieces. ShellCheck and Pandoc parse with Parsec. Elm and PureScript are compilers with hand-written lexers and precise error messages. Dhall's evaluator uses closures like stage 6's, and Clash describes hardware as lazy streams. Each stage's "Go deeper" points at the matching file in one of them.

## The finished project

The workspace is `~/learn/workspace/haskell-lang/`:

```
mini.cabal          provided, replaced each stage
.ghci               provided: ghci's search path
app/Main.hs         provided in stage 5
examples/*.mini     provided in stages 5 and 6
src/Mini/
  Token.hs          provided (1)
  Lexer.hs          1
  Syntax.hs         2, grows in 4, 5, 6
  Eval.hs           2, grows in 6
  Pretty.hs         2, grows each stage
  Parser/Core.hs    3, Monad in 4
  Parser.hs         3, statements 4, functions 6
  State.hs          4
  Interp.hs         4, rebuilt on mtl in 5
  Repl.hs           5
  Check/Random.hs   provided (6)
  Check.hs          6
  Check/Expr.hs     6
tests/              provided, read-only
build/              what the checks build
```

The `.ghci` files (at the root and in `src/Mini/`, `src/Mini/Parser/`, `src/Mini/Check/`, `app/` and `tests/`) each set ghci's search path for their directory. So `ghci Lexer.hs`, and nvim's "ghci: load current file", work anywhere in the project.

What each module holds:

- **Token**: `Pos`, `Located`, `Token`, `keywords`, `symbols`, `describe`.
- **Lexer**: `positions`, `stripComments`, `tokenize`, `lexMini`, `excerpt`.
- **Syntax**: `Expr`, `Value`, `Type`, `EvalError`, `Env`; then `Stmt` (4), `OutOfFuel` (5), and `Lam`, `App`, `LetRec`, `VClosure`, `Def` (6).
- **Eval**: `eval`, from an environment and an expression to `Either EvalError Value`; `apply` and `let rec` in stage 6.
- **Pretty**: `class Pretty`, printing with minimal parentheses.
- **Parser.Core**: `Parser`, `ParseError` (a `Semigroup`), Functor, Applicative and Alternative; `Monad` in stage 4.
- **Parser**: expressions with precedence (3), statements (4), lambda and application (6).
- **State**: `State` from scratch.
- **Interp**: `Interp` from scratch over `State` (4), then `ReaderT Config (ExceptT … (State Store))` with a step budget (5).
- **Repl**: the IO shell: commands, `:load`, error reports.
- **Check.Random**: SplitMix64.
- **Check**: `Gen`, `Arbitrary`, shrinking, `checkWith`, `quickCheck`.
- **Check.Expr**: `genExpr`, `shrinkExpr`, `prop_roundTrip`.
- **tests**: `Harness.hs` and `Stage01.hs` … `Stage06.hs`.

How the parts connect:

```
source text
  | lexMini
  v
[Located Token]
  | parseProgram           parseExpr
  v                           v
[Located Stmt]              Expr --eval env--> Value
  | runProgramWith            ^
  v                           | pretty --> String
Store (variables, output)     |
                        genExpr, shrinkExpr

REPL: getLine --> step --> pure core --> lines
```

Only `Repl.hs` (and `Main`) touch IO. Everything else is pure, so the tests can call it directly.

## Stages

- **[01-pipelines](01-pipelines/README.md)**: the lexer.
  - Builds positions by `scanl`, comment stripping by `foldr`, `tokenize`, and source excerpts.
  - Concepts: currying, partial application, sections, `.` and `$`, point-free style, `map`/`filter`/`zipWith`, `foldr`, `foldl'`, `scanl`, `span`.
  - Checks: positions; exact comment stripping; tokens, keywords, longest-match symbols, bad characters; the end token; streaming an endless input; the excerpt layout.
- **[02-data](02-data/README.md)**: the AST, `eval` returning `Either EvalError Value`, and a `Pretty` class with minimal parentheses.
  - Concepts: ADTs, pattern matching, structural recursion, `Maybe`/`Either`, records, type classes with default methods, `deriving` (`Enum`, `Bounded`).
  - Checks: an evaluation table; short-circuiting and lazy branches; exact error values; precedence-aware printing; messages.
- **[03-parsing](03-parsing/README.md)**: a `Parser` over tokens with Functor, Applicative and Alternative; `chainl1`; the expression grammar.
  - Concepts: Functor and Applicative laws in practice, currying in `f <$> p <*> q`, `Alternative`, `many`/`some`, `Semigroup` for errors, precedence climbing.
  - Checks: instances; combinators; precedence and associativity; error position, found token and expected labels; a print/parse round trip on a corpus.
- **[04-monads](04-monads/README.md)**: `Monad Parser` and statements; `State` from scratch; `Interp` (an `Either` inside a `State`) and `exec`.
  - Concepts: `>>=`, do-desugaring, `MonadFail`, context-sensitive parsing, `Either` as a monad, `State`, `traverse`/`mapM_`/`foldM`/`when`.
  - Checks: State laws and helpers; the statement grammar and its `;` rules; custom parse errors; execution, the store kept up to an error, error positions.
- **[05-real-program](05-real-program/README.md)**: `Interp` on mtl with a step budget, and the REPL shell.
  - Concepts: monad transformers, `lift`/`liftIO`, mtl classes, stack order, `Reader`/`local`, pure core with an IO shell, `Data.Map`, IO exceptions.
  - Checks: fuel counts; echo; every REPL command's exact output; `:load` of good, missing and broken files; the built `mini` binary driven through a pipe.
- **[06-functions-and-laziness](06-functions-and-laziness/README.md)**: lambdas, application, closures, and `let rec`/`def` by knot-tying; your own QuickCheck; the round-trip property.
  - Concepts: closures, lexical scope, currying in Mini itself, knot-tying, infinite lists, `deriving newtype`, generators, shrinking.
  - Checks: closures and scope; recursion; `Show`/`Eq` on closures terminate; a deterministic `Gen`; exact shrinks; the round trip passes; a broken printer is caught and shrunk.

Difficulty and XP, from each `exercise.json`:

| stage | difficulty, XP |
|---|---|
| 01-pipelines | 2, 60 |
| 02-data | 3, 80 |
| 03-parsing | 4, 100 |
| 04-monads | 4, 120 |
| 05-real-program | 4, 120 |
| 06-functions-and-laziness | 5, 150 |

## Toolchain (verified 2026-11-28)

- **GHC 9.14.1** (Homebrew), base 4.22.0.0. Plain `ghc` and `runghc` default to **GHC2021**. The cabal file says `default-language: GHC2024`, and check.sh passes `-XGHC2024`, so both agree. Under GHC2021, `\case` and stage 6's `deriving newtype` fail ("Illegal deriving strategy: newtype"). `foldl'` is in the Prelude. Every worked example was run with `runghc -XGHC2024`.
- **Global packages used**: containers 0.8, mtl 2.3.1, transformers 0.6.1.2, directory 1.3.10.0, filepath 1.5.4.0 and process 1.6.26.1, all shipped with GHC. Also present: **parsec 3.1.18.0** (a stage 3 stretch goal) and **haskeline 0.8.3.0** (a stage 5 stretch goal).
- **Not installed**: QuickCheck, random, splitmix, megaparsec and temporary. So stage 6 writes its own property tester, and SplitMix64 is provided as a 20-line module.
- **cabal-install 3.18.2.0**: `cabal build`, `cabal test` and `cabal repl` work offline with only global packages (checked in a scratch project, with and without `--offline`; in a stage 6 workspace `cabal build all` and all eight `cabal test` suites pass offline). The first run writes a default config and warns that the Hackage package list is missing; both are harmless.
- **haskell-language-server 2.15.0.0**, built for GHC 9.14.1, loads the project through the cabal cradle offline: run on `src/Mini/Lexer.hs` it reported "1 file worked". HLS needs every module listed in `mini.cabal` to exist, which is why the cabal file is replaced each stage. hlint 3.10 and fourmolu 0.21 run through HLS and on save.
- **Offline docs**: the base API pages and *Learn You a Haskell* as Markdown. The base `src/` pages are re-export stubs in base 4.22 (the code moved to ghc-internal), so they show no implementations. mtl, transformers and containers have no offline HTML, but ghci's `:doc modify`, `:info StateT` and `:doc Data.Map.Strict.insertWith` work offline (the docs are embedded in the interface files), and so does `K` in nvim.

  ```
  ~/learn/docs/haskell/base-4.22.0.0-docs/
  ~/learn/docs/haskell/lyah/source_md/
  ```

Facts found while verifying, which the build-out must respect:

- **Compiled versus interpreted loops**: a value defined in terms of itself (`let x = x + 1`) reports `<<loop>>` in compiled code but hangs forever under `runghc` and ghci. So the checks compile (`ghc --make -O0`), and also use timeouts.
- **macOS is case-insensitive**: `-outputdir build -o build/mini` fails at link time, because `build/mini` collides with the object directory `build/Mini/`. Keep binaries and objects apart (`build/obj`, `build/bin`).
- **ghci and module names**: with `ghci -isrc`, `:load Mini.Parser` by module name failed ("cannot be found locally"), while loading by file path, or `cabal repl`, works. The READMEs use `cabal repl` and file paths.
- **`lines`/`unlines` is not the identity** (it adds a final newline), and a line splitter that looks for `\n` before yielding anything breaks streaming. Both shaped stage 1's rules.
- **Furthest-error merging alone lets a far "expected …" hint override a deliberate error** (`1 + 2 := 3`). So `ParseError` has a `Custom` constructor that always wins.
- **GHC 9.14's `-Wall` includes `-Wincomplete-record-selectors`**, which warns at compile time about partial record fields in sum types. Stage 2 uses this.

## How the checks work

Every stage's `check.sh` is one line that runs `_lib/run-stages.sh`. That script:

- exits 127 with what to install if `ghc` is missing or older than 9.10 (GHC2024), or if `perl` is missing (it's used for the time limit);
- for each stage 1..N, builds every `tests/StageNN*.hs` as its own program, with `ghc --make -O0 -XGHC2024 -isrc -itests`, objects in `build/obj` and binaries in `build/bin`;
- from stage 5 on, first builds `app/Main.hs` into `build/bin/mini`, and passes its path to the tests in `MINI_BIN`;
- runs each program under a 300 s limit, and exits 0 only if every one passes.

The test programs are:

| stage | programs |
|---|---|
| 1 | `Stage01` |
| 2 | `Stage02` |
| 3 | `Stage03` |
| 4 | `Stage04`, `Stage04State` |
| 5 | `Stage05` |
| 6 | `Stage06`, `Stage06Check` |

How the checks behave:

- **Output.** A program prints a header (`stage 3 · parsing`), then `✓ name` or `✗ name: case`, followed by expected and got, then a count. A program that doesn't compile prints `✗ tests/StageNN.hs builds: your code doesn't compile yet` and GHC's first 40 lines of errors. The other programs still run.
- **Harness.** `tests/Harness.hs` uses only base. Each check is a named group of cases, and the first failing case is reported. `undefined` and `error "TODO"` read as "not written yet". Every case runs under a 3 s timeout, with exceptions caught.
- **Split programs.** Stages 4 and 6 each have a second program that needs only their new, self-contained module (`Mini.State`, `Mini.Check`). Those checks run while the type changes elsewhere are still missing.
- **Stable across stages.** Later grammar extensions don't change any expected result. Stage 3 never tests `1 2`. Error checks assert the position, the found token and *one* expected label. Stage 4 reaches `Interp` only through `runProgram`. Earlier stages compare only `VInt` and `VBool` values.
- **Properties.** Stages 1 to 5 are example-based. Stage 6 runs the learner's own `checkWith`, guarded by exact shrink results and a canary (a parenthesis-dropping printer must be caught), plus a fixed corpus.
- **The REPL.** Stage 5 drives `step` through `runShell`, with `:load` files under `build/tmp/`. It also pipes `tests/fixtures/session05.in` through the binary and compares with `session05.out`. Stage 6 does the same with `session06`.
- **cabal.** Each stage's `mini.cabal` has the same programs as test suites (`stage01`, …, `stage04-state`, `stage06-check`). The binary checks find `mini` on `PATH` there, through `build-tool-depends`.

## Status

Built and verified on 2026-11-29 with GHC 9.14.1:

- **Every stage has** `check.sh`, starter files, support files, `solution/` (the learner files of stages 1..N) and four hints in `exercise.json`.
- **Local verification.** For each stage, a workspace was made from the previous stage's `solution/`, this stage's starter and the support files of stages 1..N. The check fails on it with checks running, and passes once this stage's `solution/` is copied in.
- **`verify.py haskell-lang --require` passes all six stages** through the `learn` CLI, in about 50 s.
- **Starters that compile**: stages 1 and 3 fully. Stages 4 and 6 partly, through their split programs. Stages 2 and 5 start with a compile error that names what to add.

Still to do:

1. **Real code to read**: pin these repositories in `learn/fetch.sh`, synced to `~/learn/projects/haskell/<name>`, and add a reading quest at `learn/projects/haskell.md`. Every path and identifier below was checked against the named tag on 2026-11-28.

Candidates, with the stages each serves and the files the READMEs cite:

- **shellcheck**, `koalaman/shellcheck` at `v0.11.0`, for stages 2, 3, 5 and 6. `Parser.hs` uses Parsec, has `chainl1` in `readCondOr`, and inline `prop_` tests run by `quickCheckAll`. `Checker.hs` has `checkScript`, which takes its system interface as a parameter so tests can mock it.

  ```
  src/ShellCheck/AST.hs
  src/ShellCheck/Parser.hs
  src/ShellCheck/Checker.hs
  shellcheck.hs
  ```

- **pandoc**, `jgm/pandoc` at `3.14`, for stages 3 and 5. The Markdown reader is `ParsecT`; `PandocPure` is an `ExceptT` over two `State` layers.

  ```
  src/Text/Pandoc/Readers/Markdown.hs
  src/Text/Pandoc/Class/PandocMonad.hs
  src/Text/Pandoc/Class/PandocPure.hs
  src/Text/Pandoc/Class/PandocIO.hs
  ```

- **hadolint**, `hadolint/hadolint` at `v2.15.1`, for stages 1 and 4. It has `type Rule args = Foldl.Fold …` and its own `data State a`.

  ```
  src/Hadolint/Rule.hs
  src/Hadolint/Process.hs
  app/Main.hs
  ```

- **elm-compiler**, `elm/compiler` at `0.19.3`, for stages 1, 2, 3 and 5. `Primitives.hs` has a CPS `newtype Parser x a` with consumed/empty ok/error continuations; `Syntax.hs` has `toReport`.

  ```
  compiler/src/Parse/Primitives.hs
  compiler/src/Parse/Number.hs
  compiler/src/Parse/Variable.hs
  compiler/src/AST/Source.hs
  compiler/src/Reporting/Error/Syntax.hs
  compiler/src/Reporting/Annotation.hs
  ```

- **purescript**, `purescript/purescript` at `v0.15.17`, for stages 1, 2 and 5. The lexer is `lex :: Text -> [LexResult]`, the parser is Happy, and the REPL is a ReaderT/StateT/haskeline `InputT` stack.

  ```
  src/Language/PureScript/CST/Lexer.hs
  src/Language/PureScript/CST/Parser.y
  src/Language/PureScript/CST/Types.hs
  app/Command/REPL.hs
  src/Language/PureScript/Interactive/Types.hs
  ```

- **dhall-haskell**, `dhall-lang/dhall-haskell` at `1.42.2`, for stages 2, 3, 5 and 6. `Eval.hs` has `data Closure` and `instantiate`; the expression parser uses `<?> "expression"`.

  ```
  dhall/src/Dhall/Syntax/Expr.hs
  dhall/src/Dhall/Parser/Expression.hs
  dhall/src/Dhall/Eval.hs
  dhall/src/Dhall/Repl.hs
  dhall/src/Dhall/Pretty/Internal.hs
  ```

- **ghc**, `ghc/ghc` at `ghc-9.14.1-release` (the GitHub mirror), for stages 1 and 3. It's large, so sparse-checkout `compiler/GHC/Parser*` only.

  ```
  compiler/GHC/Parser/Lexer.x
  compiler/GHC/Parser.y
  compiler/GHC/Parser/PostProcess.hs
  ```

- **clash**, `clash-lang/clash-compiler` at `v1.10.4`, for stage 6. It has `data Signal dom a = a :- Signal dom a`, Functor and Applicative instances, and `simulate f = sample . f . fromList`.

  ```
  clash-prelude/src/Clash/Signal/Internal.hs
  clash-prelude/src/Clash/Explicit/Mealy.hs
  ```

- **bsc**, `B-Lang-org/bsc` at `2026.07.1`, for stages 1, 2 and 3. It has `data Token = Token Position LexItem`, `lexStart :: … -> String -> [Token]`, the `|||` and `.>` combinators, and `pExpr`. It's large, so sparse-checkout `src/comp`.

  ```
  src/comp/Lex.hs
  src/comp/CSyntax.hs
  src/comp/Libs/Parse.hs
  src/comp/Parser/Classic/CParser.hs
  ```

- **quickcheck**, `nick8325/quickcheck` at `2.19`, for stage 6. Its `Gen` is a function of a seed and a size (`MkGen`). It has `shrinkIntegral`, `shrinkList`, `data Rose a` and `shrinking`, and `QCGen` wraps SplitMix's `SMGen`.

  ```
  src/Test/QuickCheck/Gen.hs
  src/Test/QuickCheck/Arbitrary.hs
  src/Test/QuickCheck/Property.hs
  src/Test/QuickCheck/Random.hs
  ```

Licences: ShellCheck, Pandoc and hadolint are GPL; the others are BSD-style. All are fetched for reading only, like the existing `~/learn/projects` repositories.

## Open design questions

1. **Who types the AST?** Built as planned: stage 2's `Syntax.hs` starter holds only the module header, with its export list. So the first check prints GHC's list of the missing types. The alternative is a starter with the declarations already in it: smoother, but stage 2's ADT lesson becomes reading rather than writing.
2. **Extending types in later stages.** `Stmt` in 4, `OutOfFuel` in 5, and `Lam`/`App`/`LetRec`/`VClosure` in 6 mean a stage's main tests don't compile until the constructors are added. Per-program builds keep earlier stages reporting, and the split programs in stages 4 and 6 give feedback before then. A provided snippet or patch per stage would remove the rest of the friction.
3. **Error strategy.** Chosen: a backtracking parser whose successes carry the furthest error ("hints"), plus a `Custom` error that always wins. No `try` is needed, and errors land on the right token. The alternative is Parsec-style committed choice, as in Elm's `Parse.Primitives`: faster, and what the learner will meet in Parsec. Stage 3's stretch goal compares the two.
4. **Stack order.** Chosen: `ExceptT` over `State`, so effects before an error persist. A `:load` of a broken file keeps the variables it set, as Python's REPL does. `StateT` over `Either` would make every command all-or-nothing. Stage 5 teaches both and checks the chosen one.
5. **Runaway recursion.** Fuel counts statements and loop iterations only, so `let rec f x = f x in f 1` still hangs the REPL and grows the heap. One option is threading fuel through `eval` (`StateT Int (Either EvalError)`), which changes `eval`'s type in stage 6. The other is `System.Timeout.timeout` around forcing the result in the shell. Both are stage 6 stretch goals for now.
6. **Positions** are kept on statements, not on expressions, so a runtime error points at its statement. Expression positions would need an annotated AST, and position-stripping for the round-trip property.
7. **Closure equality.** `Eq Value` says closures are never equal, which breaks reflexivity. The alternative is dropping `Eq Value` and comparing through a projection in tests.
8. **Property tester scope.** It handles single-argument properties, with greedy shrinking over a lazy candidate list. It has no `Testable` class and no rose trees, both of which QuickCheck has. A stretch goal covers `Testable` for multi-argument properties.
9. **Stage 1's streaming check** (`take 3 (lexMini (cycle "x "))` must return) teaches why `foldr` with a lazy step works on infinite input, but it may surprise. Keep it as a check, or move it to stretch?
10. **Line editing.** haskeline is installed, and Dhall and PureScript use it. Making it the default REPL front end means testing through `InputT`. It's a stretch goal for now, with `getLine` as the default.
