# Haskell · Build: a small language, parser to REPL

## What gets built and why

You build **Mini**, a small expression-and-statement language, from the characters of a source
file up to an interactive REPL. Stage 1 turns text into located tokens. Stage 2 adds the syntax
tree, a pure evaluator and a pretty-printer. Stage 3 parses with combinators you write yourself,
and stage 4 adds statements, variables and loops. Stage 5 wraps everything in a REPL that loads
files and reports errors with line, column and a caret. Stage 6 adds first-class functions and
recursion, then checks the whole front end with a property tester you write (`parse (pretty e) ==
Right e` for thousands of random programs). By the end it looks like this:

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

Language implementations are where Haskell's paradigm is the natural tool rather than a style
choice. A syntax tree is an algebraic data type, and every pass over it is a function defined by
pattern matching that the compiler checks for missing cases. Failure is a value (`Either`), so an
evaluator can't forget an error path. A parser is a value too: small parsers combine into bigger
ones through `Functor`, `Applicative`, `Alternative` and `Monad`, the same four classes the
learner has met in the koans, now doing real work. The interpreter's effects (variables, output,
a step budget, configuration, errors) are written down in its type as `State`, `Reader` and
`Except`. You write each of them by hand first, then replace it with the mtl version once you
know what it does. Laziness pays off in stage 6: a recursive closure is an environment that
contains itself, built in one `let`. Production tools are built from the same pieces: ShellCheck
and Pandoc parse with Parsec, Elm and PureScript are compilers with hand-written lexers and
precise error messages, Dhall's evaluator uses closures like stage 6's, and Clash describes
hardware as lazy streams. Each stage's "Go deeper" points at the matching file in one of them.

## The finished project

```
haskell-lang/                    ~/learn/workspace/haskell-lang/
├── mini.cabal                   provided; replaced by each stage (lists the modules that exist so far)
├── app/Main.hs                  provided in stage 5: main = Mini.Repl.main
├── examples/*.mini              provided in stage 5: programs for :load
├── src/Mini/
│   ├── Token.hs                 provided (1): Pos, Located, Token, keywords, symbols, describe
│   ├── Lexer.hs                 1: positions, stripComments, tokenize, lexMini, excerpt
│   ├── Syntax.hs                2: Expr, Value, Type, EvalError, Env · 4: Stmt · 6: Lam/App/LetRec, closures
│   ├── Eval.hs                  2: eval :: Env -> Expr -> Either EvalError Value · 6: apply, let rec
│   ├── Pretty.hs                2: class Pretty, minimal parentheses · grows each stage
│   ├── Parser/Core.hs           3: Parser, ParseError (a Semigroup), Functor/Applicative/Alternative · 4: Monad
│   ├── Parser.hs                3: expressions with precedence · 4: statements · 6: lambda, application
│   ├── State.hs                 4: State from scratch
│   ├── Interp.hs                4: Interp from scratch over State · 5: ReaderT/ExceptT/State on mtl, fuel
│   ├── Repl.hs                  5: the IO shell: commands, :load, error reports
│   ├── Check/Random.hs          provided (6): SplitMix64
│   ├── Check.hs                 6: Gen, Arbitrary, shrinking, checkWith, quickCheck
│   └── Check/Expr.hs            6: genExpr, shrinkExpr, prop_roundTrip
└── tests/                       provided, read-only: Harness.hs, Stage01.hs … Stage06.hs
```

How the parts connect:

```
source text ──lexMini──▶ [Located Token] ──parseProgram──▶ [Located Stmt] ──runProgramWith──▶ Store
     ▲                                         │ (expressions: parseExpr ▶ Expr ──eval env──▶ Value)
     └────────────────── pretty ◀──────────────┘
REPL (IO shell): getLine ─▶ step ─▶ pure core above ─▶ printed lines / error report with excerpt
Check: genExpr ─▶ Expr ─▶ pretty ─▶ parseExpr ─▶ == original?  (shrinkExpr minimises failures)
```

Only `Repl.hs` (and `Main`) touch IO. Everything else is pure, so the tests can call it directly.

## Stages

| stage | you build | concepts | checks |
|---|---|---|---|
| [01-pipelines](01-pipelines/README.md) | the lexer: positions by `scanl`, comment stripping by `foldr`, `tokenize`, source excerpts | currying, partial application, sections, `.` and `$`, point-free style, `map`/`filter`/`zipWith`, `foldr`, `foldl'`, `scanl`, `span` | positions; exact comment stripping; tokens, keywords, longest-match symbols, bad characters; the end token; streaming an endless input; excerpt layout |
| [02-data](02-data/README.md) | the AST, `eval :: Env -> Expr -> Either EvalError Value`, a `Pretty` class with minimal parentheses | ADTs, pattern matching, structural recursion, `Maybe`/`Either`, records, type classes with default methods, `deriving` (`Enum`, `Bounded`) | evaluation table; short-circuit and branch laziness; exact error values; precedence-aware printing; messages |
| [03-parsing](03-parsing/README.md) | `Parser` over tokens with Functor/Applicative/Alternative, `chainl1`, the expression grammar | Functor and Applicative laws in practice, currying in `f <$> p <*> q`, `Alternative`, `many`/`some`, `Semigroup` for errors, precedence climbing | instances; combinators; precedence and associativity; error position, found token, expected labels; print/parse round trip on a corpus |
| [04-monads](04-monads/README.md) | `Monad Parser` and statements; `State` from scratch; `Interp` (Either inside State) and `exec` | `>>=`, do-desugaring, `MonadFail`, context-sensitive parsing, `Either` as a monad, `State`, `traverse`/`mapM_`/`foldM`/`when` | State laws and helpers; statement grammar and `;` rules; custom parse errors; execution, store kept up to an error, error positions |
| [05-real-program](05-real-program/README.md) | `Interp` on mtl (`ReaderT Config (ExceptT … (State Store))`) with a step budget; the REPL shell | monad transformers, `lift`/`liftIO`, mtl classes, stack order, `Reader`/`local`, pure core + IO shell, `Data.Map`, IO exceptions | fuel counts; echo; every REPL command's exact output; `:load` of good, missing and broken files; the built `mini` binary driven through a pipe |
| [06-functions-and-laziness](06-functions-and-laziness/README.md) | lambdas, application, closures, `let rec`/`def` by knot-tying; your own QuickCheck; the round-trip property | closures, lexical scope, currying in Mini itself, knot-tying, infinite lists, `deriving newtype`, generators, shrinking | closures and scope; recursion; `Show`/`Eq` on closures terminate; deterministic `Gen`; exact shrinks; round trip passes; a broken printer is caught and shrunk |

Difficulty and XP: 2/60, 3/80, 4/100, 4/120, 4/120, 5/150 (in each `exercise.json`).

## Toolchain (verified on 2026-11-28)

| tool | version | notes |
|---|---|---|
| GHC | 9.14.1 (Homebrew) | base 4.22.0.0. Plain `ghc`/`runghc` default to **GHC2021**; the cabal file says `default-language: GHC2024` and check.sh passes `-XGHC2024` so both agree. Under GHC2021, `\case` and stage 6's `deriving newtype` fail ("Illegal deriving strategy: newtype"). `foldl'` is in the Prelude. Every worked example was run with `runghc -XGHC2024`. |
| global packages used | containers 0.8, mtl 2.3.1, transformers 0.6.1.2, directory 1.3.10.0, filepath 1.5.4.0, process 1.6.26.1 | all ship with GHC. Also present: **parsec 3.1.18.0** (stage 3 stretch) and **haskeline 0.8.3.0** (stage 5 stretch). **Not installed:** QuickCheck, random, splitmix, megaparsec, temporary; so stage 6 writes its own property tester and SplitMix64 is provided as a 20-line module. |
| cabal-install | 3.18.2.0 | `cabal build`, `cabal test` and `cabal repl` work offline with only global packages (verified in a scratch project with `--offline` and without). The first run writes a default config and warns that the Hackage package list is missing; both are harmless. |
| haskell-language-server | 2.15.0.0 built for GHC 9.14.1 | loads the project through the cabal cradle offline (`haskell-language-server-wrapper src/Mini/Lexer.hs` → "1 file worked"). HLS needs every module in `mini.cabal` to exist, which is why the cabal file is replaced per stage. hlint (3.10) and fourmolu (0.21) run through HLS / on save. |
| offline docs | `~/learn/docs/haskell/base-4.22.0.0-docs`, `~/learn/docs/haskell/lyah/source_md` | base API pages exist (`Prelude.html`, `Data-List.html`, `Control-Applicative.html`, `Control-Monad.html`, `Data-Traversable.html`, `Control-Exception.html`, `System-IO.html`, `Text-ParserCombinators-ReadP.html`, `Control-Monad-Fix.html` …). The `src/` pages are re-export stubs in base 4.22 (implementations moved to ghc-internal), so they show no code. mtl, transformers and containers have no offline HTML, but `ghci> :doc modify`, `:info StateT` and `:doc Data.Map.Strict.insertWith` work offline (docs are embedded in the interface files), and so does `K` in nvim. |

Facts found while verifying that the build-out must respect:

- **Compiled vs interpreted loops.** A value defined in terms of itself (`let x = x + 1`) reports `<<loop>>` in compiled code but hangs forever under `runghc`/ghci. The checks therefore compile (`ghc --make -O0`) and also use timeouts.
- **macOS is case-insensitive.** `ghc -outputdir build -o build/mini` fails at link time because `build/mini` collides with the object directory `build/Mini/`. Keep binaries and objects in separate directories (`.learn/obj`, `.learn/bin`).
- **`lines`/`unlines` is not the identity** (it adds a final newline), and a hand-rolled line splitter that looks for `\n` before yielding anything breaks streaming. Both shaped stage 1's rules.
- **Furthest-error merging alone lets a far "expected …" hint override a deliberate error** (`1 + 2 := 3`), so `ParseError` has a `Custom` constructor that always wins.
- **`-Wall` in GHC 9.14 includes `-Wincomplete-record-selectors`**, which warns at compile time about partial record fields in sum types (used in stage 2).

## How the tests accumulate

- **Layout.** Each stage copies `tests/Harness.hs` and its own `tests/StageNN.hs` into the workspace, plus a new `mini.cabal`. These are learn-owned and overwritten freely. Learner files are never overwritten: a stage only adds starter files for modules that don't exist yet.
- **One executable per stage.** check.sh in stage N compiles and runs `Stage01` … `StageNN` in order, each as its own `Main` (`ghc --make -O0 -XGHC2024 -isrc -itests -outputdir .learn/obj/NN -o .learn/bin/stageNN`). A change that breaks stage 2 fails stage 5's check, and a missing constructor that stops stage 5 compiling still lets stages 1 to 4 report. Output follows the koans: a header line per stage, `✔`/`✘` per check with expected and got, a summary bar, non-zero exit on any failure, exit 127 when `ghc` is missing ("checker couldn't run"). Each check runs under `System.Timeout` (3 s), and the whole run under a 120 s alarm, like `run-koan.sh`.
- **Stable across stages.** Tests are written so later grammar extensions don't change their expected results. Stage 3 never tests `1 2` (stage 6 makes that an application). Error checks assert position, found token and that a given label is *among* the expected ones, not the full list (stage 6 adds "argument" to many lists). Stage 4's tests reach `Interp` only through `runProgram`, because stage 5 turns `Interp` from a newtype into a type synonym. `Value` gets manual `Eq`/`Show` in stage 6, so earlier tests compare only `VInt`/`VBool`.
- **Example-based until stage 6.** With no QuickCheck installed, stages 1 to 5 use fixed tables and corpora (`Harness.check name expected actual`). Stage 6 adds property checks that run *the learner's* library, guarded so a broken library can't pass vacuously. It must report the exact minimal counterexamples for two known-false properties, and it must catch a deliberately broken printer. The round trip also runs on the harness's own fixed corpus.
- **The REPL is tested twice.** Stage 5 calls `step` through `runShell` with temp files for `:load`, then builds `app/Main.hs` and pipes a script through the binary, comparing stdout. Stage 6 repeats the pipe test with functions.

## What the build-out still needs

1. **Starter files** (they compile, with `undefined` bodies, so the first `learn check` prints a ✘ list rather than a GHC error):
   stage 1 `src/Mini/Lexer.hs`; stage 2 `src/Mini/Eval.hs`, `src/Mini/Pretty.hs` and a `src/Mini/Syntax.hs` holding only the module header (the learner types the declarations from the README; see open question 1); stage 3 `src/Mini/Parser/Core.hs` (types declared, instance methods `undefined`), `src/Mini/Parser.hs`; stage 4 `src/Mini/State.hs`, `src/Mini/Interp.hs`; stage 5 `src/Mini/Repl.hs`; stage 6 `src/Mini/Check.hs`, `src/Mini/Check/Expr.hs`.
   Provided verbatim: `src/Mini/Token.hs` (stage 1), `app/Main.hs` and `examples/{fact,bad,loop,funcs}.mini` (stage 5), `src/Mini/Check/Random.hs` (stage 6). The exact text of Token.hs and Random.hs is in the stage READMEs' interface blocks.
2. **Tests**: `tests/Harness.hs` (the koans' `KoanCheck` adapted: `check`, `checkWith`, `checkIO`, timeouts, exception capture) and `tests/StageNN.hs`. Each README's "What the checks test" is the spec.
3. **Reference solution** per stage, as `solution/` in each stage dir. A complete scratch prototype was built while writing this outline. Every interface, rule and example output in the READMEs comes from running it with GHC 9.14.1, but it isn't committed; the build-out writes the real one against these specs.
4. **check.sh and `_lib/`** (`run-stage.sh` doing the per-stage compile/run loop above) and a `_verify.sh` like the koans' (starter fails, solution passes, starter compiles).
5. **`mini.cabal` per stage**: library `mini` (`hs-source-dirs: src`, `default-language: GHC2024`, `-Wall`, depends on base, containers, mtl, transformers, directory, filepath), `executable mini` from stage 5, `test-suite stageNN` per stage.
6. **learn support for `"kind": "project"`**: one workspace per track, carrying files between stages, catch-up from the reference (see `_planned/README.md`).
7. **nvim**: add a `cabal repl` overseer task. The existing "ghci: load current file" runs `ghci` in the file's own directory, which can't resolve `import Mini.Token` inside a project. (That change is outside this folder.)
8. **Hints** for each `exercise.json` (empty for now).
9. **Real code to read: repos to pin in `learn/fetch.sh`**, synced to `~/learn/projects/haskell/<name>`, plus a `learn/projects/haskell.md` reading quest. All paths and identifiers below were checked against the named tag on 2026-11-28.

| name | repo @ tag | serves | files cited in the READMEs |
|---|---|---|---|
| shellcheck | koalaman/shellcheck @ v0.11.0 | 2, 3, 5, 6 | `src/ShellCheck/AST.hs`, `src/ShellCheck/Parser.hs` (Parsec, `chainl1` in `readCondOr`, inline `prop_` tests run by `quickCheckAll`), `src/ShellCheck/Checker.hs` (`checkScript :: Monad m => SystemInterface m -> …`), `shellcheck.hs` |
| pandoc | jgm/pandoc @ 3.14 | 3, 5 | `src/Text/Pandoc/Readers/Markdown.hs` (`type MarkdownParser m = ParsecT …`), `src/Text/Pandoc/Class/PandocMonad.hs`, `src/Text/Pandoc/Class/PandocPure.hs` (`ExceptT PandocError (StateT CommonState (State PureState))`), `src/Text/Pandoc/Class/PandocIO.hs` |
| hadolint | hadolint/hadolint @ v2.15.1 | 1, 4 | `src/Hadolint/Rule.hs` (`type Rule args = Foldl.Fold …`, its own `data State a`), `src/Hadolint/Process.hs`, `app/Main.hs` |
| elm-compiler | elm/compiler @ 0.19.3 | 1, 2, 3, 5 | `compiler/src/Parse/Primitives.hs` (CPS `newtype Parser x a` with consumed/empty ok/err continuations), `compiler/src/Parse/Number.hs`, `compiler/src/Parse/Variable.hs`, `compiler/src/AST/Source.hs`, `compiler/src/Reporting/Error/Syntax.hs` (`toReport`), `compiler/src/Reporting/Annotation.hs` |
| purescript | purescript/purescript @ v0.15.17 | 1, 2, 5 | `src/Language/PureScript/CST/Lexer.hs` (`lex :: Text -> [LexResult]`), `src/Language/PureScript/CST/Parser.y` (Happy), `src/Language/PureScript/CST/Types.hs`, `app/Command/REPL.hs` (ReaderT/StateT/haskeline `InputT` stack), `src/Language/PureScript/Interactive/Types.hs` |
| dhall-haskell | dhall-lang/dhall-haskell @ 1.42.2 | 2, 3, 5, 6 | `dhall/src/Dhall/Syntax/Expr.hs`, `dhall/src/Dhall/Parser/Expression.hs` (`<?> "expression"`), `dhall/src/Dhall/Eval.hs` (`data Closure a = Closure !Text !(Environment a) !(Expr Void a)`, `instantiate`), `dhall/src/Dhall/Repl.hs`, `dhall/src/Dhall/Pretty/Internal.hs` |
| ghc | ghc/ghc @ ghc-9.14.1-release (GitHub mirror) | 1, 3 | `compiler/GHC/Parser/Lexer.x` (Alex), `compiler/GHC/Parser.y` (Happy), `compiler/GHC/Parser/PostProcess.hs`. Large: sparse-checkout `compiler/GHC/Parser*` only. |
| clash | clash-lang/clash-compiler @ v1.10.4 | 6 | `clash-prelude/src/Clash/Signal/Internal.hs` (`data Signal dom a = a :- Signal dom a`, Functor/Applicative instances, `simulate f = sample . f . fromList`), `clash-prelude/src/Clash/Explicit/Mealy.hs` |
| bsc | B-Lang-org/bsc @ 2026.07.1 | 1, 3 | `src/comp/Lex.hs` (`data Token = Token Position LexItem`, `lexStart :: … -> String -> [Token]`), `src/comp/Libs/Parse.hs` (`|||`, `.>`, `many`), `src/comp/Parser/Classic/CParser.hs` (`pExpr`). Large: sparse-checkout `src/comp`. |
| quickcheck | nick8325/quickcheck @ 2.19 | 6 | `src/Test/QuickCheck/Gen.hs` (`newtype Gen a = MkGen { unGen :: QCGen -> Int -> a }`), `src/Test/QuickCheck/Arbitrary.hs` (`shrinkIntegral`, `shrinkList`), `src/Test/QuickCheck/Property.hs` (`data Rose a`, `shrinking`) |

Licences: ShellCheck, Pandoc and hadolint are GPL; the others are BSD-style. All are fetched for
reading only, like the existing `~/learn/projects` repos.

## Open design questions

1. **Who types the AST?** The plan has the learner write `Syntax.hs` from the README, so stage 2's tests don't compile until the declarations exist. The alternative is a starter with the declarations already in it. That's smoother, but stage 2's ADT lesson becomes reading rather than writing.
2. **Extending types in later stages** (Stmt in 4, `OutOfFuel` in 5, `Lam`/`App`/`LetRec`/`VClosure` in 6) means that stage's tests don't compile until the constructors are added. Per-stage executables keep earlier stages reporting. A provided snippet or patch per stage would remove the friction.
3. **Error strategy.** Chosen: a backtracking parser whose successes carry the furthest error ("hints"), plus a `Custom` error that always wins. No `try` is needed, and errors land on the right token. The alternative is Parsec-style committed choice (consumed/empty, as in Elm's `Parse.Primitives`), which is faster and is what the learner will meet in Parsec. Stage 3's stretch goal compares the two.
4. **Stack order.** Chosen: `ExceptT` over `State`, so effects before an error persist (`:load` of a broken file keeps the variables it set, as Python's REPL does). `StateT` over `Either` would make every command all-or-nothing. Stage 5 teaches both and checks the chosen one.
5. **Runaway recursion.** Fuel counts statements and loop iterations only, so `let rec f x = f x in f 1` still hangs the REPL (and grows the heap). Options: thread fuel through `eval` (`StateT Int (Either EvalError)`, which changes `eval`'s type in stage 6), or `System.Timeout.timeout` around forcing the result in the shell. Both are stage 6 stretch goals for now.
6. **Positions** are kept on statements, not on expressions, so a runtime error points at its statement. Expression positions would need an annotated AST and position-stripping for the round-trip property.
7. **Closure equality.** `Eq Value` says closures are never equal, which breaks reflexivity. The alternative is dropping `Eq Value` and comparing through a projection in tests.
8. **Property tester scope.** Single-argument properties with greedy shrinking over a lazy candidate list. No `Testable` class and no rose trees (QuickCheck has both). A stretch goal covers `Testable` for multi-argument properties.
9. **Stage 1's streaming check** (`take 3 (lexMini (cycle "x "))` must return) teaches why `foldr` with a lazy step works on infinite input, but it may surprise. Keep it as a check, or move it to stretch?
10. **Line editing.** haskeline is installed, and Dhall and PureScript use it. Making it the default REPL front end means testing through `InputT`. It's a stretch goal for now, with `getLine` as the default.
