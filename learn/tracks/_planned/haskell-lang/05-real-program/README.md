# Stage 5 · A real program: transformers and a REPL

At the end of this stage `mini` is a program you can run. It has a prompt, `:load` for files,
`:env` and `:reset`, and error reports that name the file, line and column, with the offending line
and a caret. The interpreter underneath is rebuilt on mtl's monad transformers, with a step budget
so an endless loop stops instead of hanging the session.

## Where this shows up for real

Real tools have the same structure: a pure core that does the work and a thin IO shell around it.
ShellCheck's `checkScript :: Monad m => SystemInterface m -> CheckSpec -> m CheckResult` takes
its file access as a parameter. The command-line tool runs it in `IO`, and the tests run it in a
pure monad with a mocked file system. Pandoc does the same with `PandocIO` and `PandocPure`. The
PureScript and Dhall REPLs are a stack of `ReaderT` (settings), `StateT` (what's been defined) and
an input layer over `IO`. Your REPL is that design at small scale. `runProgramWith` stays a pure
function, so the checks can call it directly. Only `Repl.hs` reads lines, opens files and prints.

The other half is **transformers**. In stage 4 you wrote "State with failure" as a newtype by
hand. mtl gives you each effect as a layer (`ReaderT` for configuration, `ExceptT` for errors,
`StateT` for state) that you stack in any order. The order *means* something. With `ExceptT` on
top of `State`, an error keeps the state reached so far; with `StateT` on top of `Either`, an error
throws the state away. That's the difference between a REPL where a failing `:load` keeps the
variables it set before the error and one where every command is all-or-nothing. Pandoc's
`PandocPure` picks the first order, and so does Mini.

## What you'll learn

- **Monad transformers:** `StateT s m a` is `s -> m (a, s)`, a state layer over any monad `m`, so effects stack.
- **`lift` and `liftIO`:** run an action from a lower layer, for example `IO` underneath `StateT`.
- **mtl classes:** write `(MonadState Store m, MonadError e m) => …` and let the stack supply the instances, so code doesn't name its exact stack.
- **Stack order:** `ExceptT e (State s)` keeps state on error; `StateT s (Either e)` loses it.
- **`ReaderT` and `local`:** read-only configuration that a sub-computation can override temporarily.
- **Pure core, IO shell:** the testable part has no IO, and the IO part has no logic.
- **IO in practice:** `readFile` with `try` for `IOException`, `hFlush` after a prompt, `isEOF`, `getArgs`.
- **`Data.Map`:** `insert`, `lookup`, `member`, `toAscList`, the environment you've been passing all along.

## Concepts, worked through

The snippets form `Transformers.hs`; `runghc -XGHC2024 Transformers.hs` prints the output at the end.

**A pure core with an IO shell.** The command interpreter below is pure: `State KV [String]`, a
map in and lines out. The shell is `StateT KV IO`: it owns the map across commands, runs the pure
core with `runState`, and does the printing. `liftIO` lifts an `IO` action into the `StateT` layer.

```haskell
import Control.Exception (IOException, try)
import Control.Monad (forM_, when)
import Control.Monad.Except (ExceptT, MonadError, runExceptT, throwError)
import Control.Monad.IO.Class (MonadIO, liftIO)
import Control.Monad.Reader (Reader, ask, local, runReader)
import Control.Monad.State.Strict (MonadState, State, StateT, execStateT, get, gets, modify, put, runState, runStateT)
import Data.Map.Strict qualified as Map

type KV = Map.Map String String

command :: String -> State KV [String]
command line = case words line of
  ["set", k, v] -> [] <$ modify (Map.insert k v)
  ["get", k] -> gets (\m -> [Map.findWithDefault ("no key " ++ k) k m])
  ["keys"] -> gets Map.keys
  _ -> pure ["bad command: " ++ line]

shell :: [String] -> StateT KV IO ()
shell inputs = forM_ inputs $ \l -> do
  m <- get
  let (out, m') = runState (command l) m
  put m'
  liftIO (mapM_ putStrLn out)
```

**One program, two stack orders.** `bump` doesn't name a stack. It only needs *some* monad with
`Int` state and `String` errors, and mtl's classes provide `modify`, `get` and `throwError` for
any stack that has those layers. Run it in two stacks and watch what happens to the counter when
the error hits at 3:

```haskell
bump :: (MonadState Int m, MonadError String m) => m ()
bump = do
  modify (+ 1)
  n <- get
  when (n == 3) (throwError "three is too many")

keepsState :: (Either String (), Int)
keepsState = runState (runExceptT (mapM_ (const bump) [1 .. 5 :: Int] :: ExceptT String (State Int) ())) 0

losesState :: Either String ((), Int)
losesState = runStateT (mapM_ (const bump) [1 .. 5 :: Int]) 0
```

Read the types of the results: `(Either String (), Int)` always has a final state;
`Either String ((), Int)` has one only on success. Your stage 4 `Interp` was the first shape.

**Reader and `local`.** `ask` reads the configuration; `local f m` runs `m` with a modified
configuration and restores it afterwards. Indenting a tree printer is the classic use. Your REPL
uses it to turn echo on for typed lines and off for `:load`ed files.

```haskell
data Tree = Node String [Tree]

render :: Tree -> Reader Int [String]
render (Node x kids) = do
  depth <- ask
  rest <- local (+ 2) (concat <$> traverse render kids)
  pure ((replicate depth ' ' ++ x) : rest)
```

**Constraints instead of a concrete stack**, with IO this time. `MonadIO m` means "`liftIO` works
here", so `logged` runs in any stack with `IO` at the bottom and `Int` state somewhere in it:

```haskell
logged :: (MonadIO m, MonadState Int m) => String -> m ()
logged msg = do
  modify (+ 1)
  n <- get
  liftIO (putStrLn (show n ++ ": " ++ msg))

main :: IO ()
main = do
  final <- execStateT (shell ["set width 32", "get width", "get depth", "keys", "frobnicate"]) Map.empty
  print final
  print keepsState
  print losesState
  mapM_ putStrLn (runReader (render (Node "top" [Node "alu" [Node "adder" []], Node "regs" []])) 0)
  _ <- execStateT (logged "start" >> logged "done") (0 :: Int)
  r <- try (readFile "/nonexistent/file.mini")
  putStrLn (either (\e -> "cannot read: " ++ show (e :: IOException)) id r)
```

```
32
no key depth
width
bad command: frobnicate
fromList [("width","32")]
(Left "three is too many",3)
Left "three is too many"
top
  alu
    adder
  regs
1: start
2: done
cannot read: /nonexistent/file.mini: openFile: does not exist (No such file or directory)
```

`try` needs to know which exceptions to catch, so the handler's argument carries a type
annotation (`e :: IOException`). Catching `SomeException` would also catch `Ctrl-C`.

| layer | type | run with | inside it |
|---|---|---|---|
| `ReaderT r m` | `r -> m a` | `runReaderT m r` | `ask`, `asks f`, `local f m` |
| `StateT s m` | `s -> m (a, s)` | `runStateT m s` | `get`, `put`, `modify`, `gets f` |
| `ExceptT e m` | `m (Either e a)` | `runExceptT m` | `throwError e`, `catchError m h` |
| any of them over `IO` | | | `liftIO io` |

## Your task

Rewrite **`src/Mini/Interp.hs`** on mtl and write **`src/Mini/Repl.hs`** (a starter with
signatures). Add `OutOfFuel` to `EvalError` and its message to `Pretty.hs`. Provided:
**`app/Main.hs`** (`main = Mini.Repl.main`) and **`examples/*.mini`**. `mini.cabal` now builds an
executable `mini`.

```haskell
-- Mini/Interp.hs (stage 4's exports stay, with the same meaning)
data Config = Config { maxSteps :: Int, echo :: Bool }
defaultConfig :: Config                         -- maxSteps = 100000, echo = False
type Interp = ReaderT Config (ExceptT (Located EvalError) (State Store))   -- replaces the newtype
clearOutput    :: Store -> Store                -- the same store with no printed lines
runProgramWith :: Config -> Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)
runProgram     :: Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)   -- = runProgramWith defaultConfig
-- EvalError gains:  | OutOfFuel Int

-- Mini/Repl.hs
type Shell = ReaderT Config (StateT Store IO)
data Outcome = Continue [String] | Quit deriving (Eq, Show)
runShell :: Config -> Store -> Shell a -> IO (a, Store)
step     :: String -> Shell Outcome             -- one line of input → lines to print
main     :: IO ()
```

1. **`Interp` on mtl.** Use `get`/`gets`/`modify'` from `MonadState`, `throwError` from `MonadError`, and `asks` from `MonadReader`. If stage 4's `exec` went through small helpers (set a variable, print a line, evaluate here, fail here), only those helpers change. `Mini.State` stays (its checks still run) but `Interp` no longer uses it.
2. **Fuel.** `runProgramWith` starts a step count at 0. Each statement costs one step before it runs, and each completed `while` iteration costs one more. If a cost is due when the count already equals `maxSteps`, execution stops with `OutOfFuel maxSteps` at that statement's position (the `while` for an iteration cost). `var n = 0; while n < 3 { n := n + 1 }` uses exactly 8 steps: it succeeds with `maxSteps = 8` and fails with 7. `var i = 0; while true { i := i + 1 }` with `maxSteps = 5` fails at the `while` (1:12) with `i == 2`.
3. **Echo.** When `echo` is on, an expression statement appends `pretty` of its value to the printed lines. `print` prints regardless.
4. **`step` input handling.** `step` trims the line, then:
   - empty → `Continue []`; `:quit` or `:q` → `Quit`; `:help` → a few lines that include `:load`.
   - `:env` → `name = value` for each variable, sorted by name, or `(no variables)`.
   - `:reset` → store emptied, `["store cleared"]`.
   - `:load PATH` → read the file. If it can't be read: `["cannot read PATH: …"]`. Otherwise parse it and run it with echo **off** (`local`). Output is the printed lines, then `loaded PATH`.
   - any other `:word` → `["unknown command ':word' (try :help)"]`.
   - anything else is a program from source `<repl>`, run with echo **on**.
5. **Errors.** A parse or runtime error ends the command. Output is the lines printed before it, then `SOURCE:L:C: MESSAGE` (the message is `renderError` minus its position for parse errors, `pretty` of the `EvalError` for runtime errors), then the two lines of stage 1's `excerpt` at that position. Effects before a runtime error stay in the store.
6. **Output is drained.** After each command the store's printed lines are cleared (`clearOutput`), so the next command starts with none.
7. **`main`** loads any files named on the command line (as `:load`), then loops: print `mini> ` without a newline, flush, stop at end of input (printing a newline) or `Quit`, otherwise print `step`'s lines. It never exits on a Mini error.

Example session (`examples/bad.mini` is `var x = 6; print x * 7; var y = x / (x - 6); print 1`, one statement per line):

```
mini> var x = 2
mini> x * 21
42
mini> 1 + * 2
<repl>:1:5: expected expression, found '*'
  1 + * 2
      ^
mini> :load examples/bad.mini
42
examples/bad.mini:3:1: division by zero
  var y = x / (x - 6);
  ^
mini> :env
x = 6
mini> while true { x := x }
<repl>:1:1: stopped after 100000 steps; is there an endless loop?
  while true { x := x }
  ^
mini> :frob
unknown command ':frob' (try :help)
```

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| stage 4 behaviour | stage 4's checks, unchanged, through `runProgram` | `exec`'s meaning changed during the rewrite |
| store survives errors | `runProgramWith` returns the store reached before an error | the stack in the other order (`StateT` over `Either`) |
| fuel | both examples in rule 2, exactly; `OutOfFuel` position; the count restarts each run | iterations not charged, or the count kept across runs |
| echo | expression statements print only with `echo = True`; `print` always does | echo read from the store instead of the `Reader` |
| step: commands | `:quit`, `:q`, `:help`, `:env` (sorted, empty case), `:reset`, unknown commands, blank lines | `words` not used, so `:env ` with a trailing space misses |
| step: programs | echoed values, a parse error report, a runtime error report (all three lines exactly) | the position printed twice, or the excerpt missing |
| :load | a good file (output then `loaded`), a missing file, a parse error on line 3, a runtime error that keeps earlier variables (`:env` afterwards) | echo left on for files, or the file path missing from the report |
| output drained | two commands in a row don't repeat output | `clearOutput` not applied |
| the binary | builds `app/Main.hs` and pipes a script into `mini`; compares stdout exactly, prompts included | prompt not flushed, or a newline after the prompt |

Stages 1 to 4 run first. The `:load` checks write their files to a temporary directory.

## Run it by hand

```
cabal run mini                      # the REPL; Ctrl-D or :quit to leave
cabal run mini -- examples/fact.mini
printf 'var x = 2\nx * 21\n' | cabal run -v0 mini
cabal repl
ghci> fst <$> runShell defaultConfig emptyStore (step "var x = 1; print x + 1")
Continue ["2"]
```

Without cabal: `ghc -XGHC2024 -isrc -outputdir .build/obj -o .build/bin/mini app/Main.hs`. Keep the
binary out of the object directory: on macOS's case-insensitive disk, `.build/mini` and
`.build/Mini/` are the same name and the link step fails.

## When it goes wrong

- **"No instance for ‘MonadState Store …’"** or a type error a page long. The stack type and the operation disagree. `K` on `exec` shows the type GHC inferred, so compare it with `Interp`. A common cause is importing `get` from `Mini.State` instead of mtl.
- **The prompt appears after the output, or not at all.** `stdout` is line-buffered, so `putStr "mini> "` sits in the buffer until a newline. `hFlush stdout` after the prompt fixes it.
- **The REPL dies on a bad file.** `readFile` throws `IOException`; catch it with `try` at the point of reading and turn it into an output line. Don't catch `SomeException`.
- **A long loop eats memory before running out of fuel.** Lazy state: `modify (\st -> st { steps = steps st + 1 })` stores a growing chain of unevaluated `+ 1`s. `Control.Monad.State.Strict` is strict in the (result, state) pair but not in the state's contents; `modify'` forces the new state, and a strict field (`steps :: !Int`) forces the count.
- **Variables vanish after an error.** The stack order. Write out what `runExceptT` and `runState` each return, outermost last.
- **Stepping through the shell.** ghci's debugger works on IO code too: `:break step`, then `main` in ghci, then `:step`.

## Go deeper

- *Learn You a Haskell*: `~/learn/docs/haskell/lyah/source_md/for-a-few-monads-more.md` ("Reader? Ugh, not this joke again.", "Tasteful stateful computations", "Error error on the wall"), `input-and-output.md` ("Files and streams", "Command line arguments", "Exceptions"), `modules.md` ("Data.Map"). `learn docs haskell`.
- Reference: `~/learn/docs/haskell/base-4.22.0.0-docs/System-IO.html` (`hFlush`, `isEOF`, `hSetBuffering`), `Control-Exception.html` (`try`, `evaluate`), `System-IO-Error.html`, `System-Environment.html`. mtl, transformers and containers have no offline HTML, but in ghci `:doc modify`, `:info ExceptT`, `:browse Control.Monad.Reader` and `:doc Data.Map.Strict.alter` work offline, and so does `K` in nvim.
- Real code, from `~/learn/projects/haskell/<name>` once fetched:
  - **shellcheck**: `src/ShellCheck/Checker.hs`. `checkScript :: Monad m => SystemInterface m -> CheckSpec -> m CheckResult` is the pure core; its tests run it with `runIdentity` and a `mockedSystemInterface`. `shellcheck.hs` is the IO shell.
  - **pandoc**: `src/Text/Pandoc/Class/PandocMonad.hs` (a class with `MonadError PandocError` as a superclass), `src/Text/Pandoc/Class/PandocIO.hs` and `src/Text/Pandoc/Class/PandocPure.hs`: one class, an IO instance and a pure instance, with the same `ExceptT`-over-state order as yours.
  - **purescript**: `app/Command/REPL.hs` builds its runner as `runReaderT config . evalStateT initialState . runInputT …`, a REPL stack like yours with haskeline on top. `src/Language/PureScript/Interactive/Types.hs` has its `data Command` and `PSCiState`.
  - **dhall-haskell**: `dhall/src/Dhall/Repl.hs`, a REPL written against `MonadState` with haskeline.
  - **elm-compiler**: `compiler/src/Reporting/Error/Syntax.hs`, whose `toReport` turns parse errors into Elm's well-known messages. It's thousands of lines of what your `report` does in five.
- Stretch goals (unchecked):
  1. Line editing and history with **haskeline** (installed): run the loop in `InputT Shell` with `getInputLine`, as PureScript and Dhall do. Keep `step` unchanged, so the checks still pass.
  2. Make commands all-or-nothing behind a `:atomic on` setting: keep a copy of the store and restore it on error. Which layer would you change if you did it with types instead?
  3. Add `:time EXPR`, which reports the steps used. Where does the count live, and which layer reads it?
