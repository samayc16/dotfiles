# Stage 5 · A real program: the REPL

At the end of this stage `mini` is a program you can run. It has a prompt, `:load` for files, `:env` and `:reset`, and error reports that name the file, line and column, with the offending line and a caret. The interpreter underneath is rebuilt on mtl's monad transformers, with a step budget so an endless loop stops instead of hanging the session.

## Where this shows up for real

Real tools have the same structure: a pure core that does the work, and a thin IO shell around it.

ShellCheck's `checkScript` takes its file access as a parameter. The command-line tool runs it in `IO`; the tests run it in a pure monad with a mocked file system. Pandoc does the same with `PandocIO` and `PandocPure`. The PureScript and Dhall REPLs are a stack of `ReaderT` (settings), `StateT` (what's been defined) and an input layer over `IO`.

Your REPL is that design at small scale. `runProgramWith` stays a pure function, so the checks can call it directly. Only `Repl.hs` reads lines, opens files and prints.

The other half is **transformers**. In stage 4 you wrote "State with failure" as a newtype by hand. mtl gives you each effect as a layer that you stack in any order: `ReaderT` for configuration, `ExceptT` for errors, `StateT` for state.

The order *means* something. With `ExceptT` on top of `State`, an error keeps the state reached so far. With `StateT` on top of `Either`, an error throws the state away. That's the difference between a REPL where a failing `:load` keeps the variables it set before the error, and one where every command is all-or-nothing. Pandoc's `PandocPure` picks the first order, and so does Mini.

## What you'll learn

- **Monad transformers**: `StateT s m a` is `s -> m (a, s)`, a state layer over any monad `m`, so effects stack.
- **`lift` and `liftIO`**: run an action from a lower layer, for example `IO` underneath `StateT`.
- **mtl classes**: write `(MonadState Store m, MonadError e m) => …` and let the stack supply the instances, so code doesn't name its exact stack.
- **Stack order**: `ExceptT e (State s)` keeps the state on error; `StateT s (Either e)` loses it.
- **`ReaderT` and `local`**: read-only configuration that a sub-computation can override for a while.
- **Pure core, IO shell**: the testable part has no IO, and the IO part has no logic.
- **IO in practice**: `readFile` with `try` for `IOException`, `hFlush` after a prompt, `isEOF`, `getArgs`.
- **`Data.Map`**: `insert`, `lookup`, `member`, `toAscList`. It's the environment you've been passing all along.

## Concepts, worked through

The snippets form `Transformers.hs`, and its output is at the end. Run it with:

```
runghc -XGHC2024 Transformers.hs
```

### A pure core with an IO shell

The command interpreter below is pure: `State KV [String]`, a map in and lines out. The shell is `StateT KV IO`. It owns the map across commands, runs the pure core with `runState`, and does the printing. `liftIO` lifts an `IO` action into the `StateT` layer.

```haskell
import Control.Exception (IOException, try)
import Control.Monad (forM_, when)
import Control.Monad.Except
  (MonadError, runExceptT, throwError)
import Control.Monad.IO.Class (MonadIO, liftIO)
import Control.Monad.Reader (Reader, ask, local, runReader)
import Control.Monad.State.Strict
  ( MonadState, State, StateT, execStateT, get, gets
  , modify, put, runState, runStateT )
import Data.Map.Strict qualified as Map
import System.IO.Error (ioeGetErrorString)

type KV = Map.Map String String

command :: String -> State KV [String]
command line = case words line of
  ["set", k, v] -> [] <$ modify (Map.insert k v)
  ["get", k] -> gets (\m -> [Map.findWithDefault "-" k m])
  ["keys"] -> gets Map.keys
  _ -> pure ["bad command: " ++ line]

shell :: [String] -> StateT KV IO ()
shell inputs = forM_ inputs $ \l -> do
  m <- get
  let (out, m') = runState (command l) m
  put m'
  liftIO (mapM_ putStrLn out)
```

### One program, two stack orders

`bump` doesn't name a stack. It needs only *some* monad with `Int` state and `String` errors, and mtl's classes provide `modify`, `get` and `throwError` for any stack that has those layers.

Run it in two stacks and watch what happens to the counter when the error hits at 3:

```haskell
bump :: (MonadState Int m, MonadError String m) => m ()
bump = do
  modify (+ 1)
  n <- get
  when (n == 3) (throwError "three is too many")

bumps :: (MonadState Int m, MonadError String m) => m ()
bumps = mapM_ (const bump) [1 .. 5 :: Int]

keepsState :: (Either String (), Int)
keepsState = runState (runExceptT bumps) 0

losesState :: Either String ((), Int)
losesState = runStateT bumps 0
```

Read the result types. `(Either String (), Int)` always has a final state; `Either String ((), Int)` has one only on success. Your stage 4 `Interp` was the first shape.

### Reader and local

`ask` reads the configuration. `local f m` runs `m` with a modified configuration and restores it afterwards. Indenting a tree printer is the classic use. Your REPL uses it to turn echo on for typed lines and off for `:load`ed files.

```haskell
data Tree = Node String [Tree]

render :: Tree -> Reader Int [String]
render (Node x kids) = do
  depth <- ask
  rest <- local (+ 2) (concat <$> traverse render kids)
  pure ((replicate depth ' ' ++ x) : rest)
```

### Constraints, not a fixed stack

Now with IO. `MonadIO m` means "`liftIO` works here", so `logged` runs in any stack with `IO` at the bottom and `Int` state somewhere in it.

```haskell
logged :: (MonadIO m, MonadState Int m) => String -> m ()
logged msg = do
  modify (+ 1)
  n <- get
  liftIO (putStrLn (show n ++ ": " ++ msg))

main :: IO ()
main = do
  let cmds = ["set w 32", "get w", "get d", "keys", "frob"]
  final <- execStateT (shell cmds) Map.empty
  print final
  print keepsState
  print losesState
  let alu = Node "alu" [Node "add" []]
      t = Node "top" [alu, Node "regs" []]
  mapM_ putStrLn (runReader (render t) 0)
  let twice = logged "start" >> logged "done"
  _ <- execStateT twice (0 :: Int)
  r <- try (readFile "/missing.mini")
  putStrLn (either cannot id r)
  where
    cannot :: IOException -> String
    cannot e = "cannot read: " ++ ioeGetErrorString e
```

Output:

```
32
-
w
bad command: frob
fromList [("w","32")]
(Left "three is too many",3)
Left "three is too many"
top
  alu
    add
  regs
1: start
2: done
cannot read: does not exist
```

`try` needs to know which exceptions to catch, so the handler's argument has a type (`IOException`). Catching `SomeException` would also catch `Ctrl-C`.

### Summary

| layer | operations |
|---|---|
| `ReaderT r m` | `ask`, `asks`, `local` |
| `StateT s m` | `get`, `put`, `modify`, `gets` |
| `ExceptT e m` | `throwError`, `catchError` |
| anything over `IO` | `liftIO` |

Each runs with its own function: `runReaderT m r`, `runStateT m s`, `runExceptT m`.

## Your task

Rewrite **`src/Mini/Interp.hs`** on mtl, and write **`src/Mini/Repl.hs`** (a starter with signatures). Add `OutOfFuel` to `EvalError`, and its message to `Pretty.hs`.

Provided: **`app/Main.hs`** (`main = Mini.Repl.main`) and **`examples/*.mini`**. `mini.cabal` now builds an executable called `mini`.

```haskell
-- Mini/Interp.hs: stage 4's exports stay, same meaning
data Config = Config
  { maxSteps :: Int
  , echo :: Bool
  }

-- maxSteps = 100000, echo = False
defaultConfig :: Config

-- replaces the stage 4 newtype
type Interp =
  ReaderT Config
    (ExceptT (Located EvalError) (State Store))

-- the same store with no printed lines
clearOutput :: Store -> Store

runProgramWith
  :: Config -> Store -> [Located Stmt]
  -> (Either (Located EvalError) (), Store)

-- runProgramWith defaultConfig
runProgram
  :: Store -> [Located Stmt]
  -> (Either (Located EvalError) (), Store)

-- EvalError gains:
--   | OutOfFuel Int
```

```haskell
-- Mini/Repl.hs
type Shell = ReaderT Config (StateT Store IO)

data Outcome = Continue [String] | Quit
  deriving (Eq, Show)

runShell :: Config -> Store -> Shell a -> IO (a, Store)

-- one line of input, to the lines to print
step :: String -> Shell Outcome

main :: IO ()
```

1. **`Interp` on mtl.** Use `get`, `gets` and `modify'` from `MonadState`, `throwError` from `MonadError`, and `asks` from `MonadReader`. If stage 4's `exec` went through small helpers (set a variable, print a line, evaluate here, fail here), only those helpers change. `Mini.State` stays, and its checks still run, but `Interp` no longer uses it.
2. **Fuel.** `runProgramWith` starts a step count at 0. Each statement costs one step before it runs, and each completed `while` iteration costs one more. If a cost is due when the count already equals `maxSteps`, execution stops with `OutOfFuel maxSteps` at that statement's position (the `while`, for an iteration).
3. **Fuel examples.** `var n = 0; while n < 3 { n := n + 1 }` uses exactly 8 steps: it succeeds with `maxSteps = 8` and fails with 7. `var i = 0; while true { i := i + 1 }` with `maxSteps = 5` fails at the `while` (1:12), with `i` equal to 2.
4. **Echo.** When `echo` is on, an expression statement appends `pretty` of its value to the printed lines. `print` prints either way.
5. **Commands.** `step` trims the line, then:
   - An empty line gives `Continue []`. `:quit` or `:q` gives `Quit`. `:help` gives a few lines that include `:load`.
   - `:env` gives `name = value` for each variable, sorted by name, or `(no variables)`.
   - `:reset` empties the store and prints `store cleared`.
   - `:load PATH` reads the file. If it can't be read, the output is `cannot read PATH: …`. Otherwise it parses and runs the file with echo **off** (`local`), and the output is the printed lines, then `loaded PATH`.
   - Any other `:word` gives `unknown command ':word' (try :help)`.
   - Anything else is a program from the source `<repl>`, run with echo **on**.
6. **Errors.** A parse or runtime error ends the command. The output is the lines printed before it, then `SOURCE:L:C: MESSAGE`, then the two lines of stage 1's `excerpt` at that position. For parse errors the message is `renderError`'s, without its position; for runtime errors it's `pretty` of the `EvalError`. Effects before a runtime error stay in the store.
7. **Output is drained.** After each command the store's printed lines are cleared (`clearOutput`), so the next command starts with none.
8. **`main`.** It loads any files named on the command line, as `:load` does, then loops: print `mini> ` without a newline and flush. At end of input it prints a newline and stops; on `Quit` it stops. Otherwise it prints `step`'s lines. It never exits on a Mini error.
9. **The message.** `pretty (OutOfFuel 100000)` is `out of fuel after 100000 steps`.

Example session. `examples/bad.mini` holds four statements, one per line:

```
var x = 6;
print x * 7;
var y = x / (x - 6);
print 1
```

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
<repl>:1:1: out of fuel after 100000 steps
  while true { x := x }
  ^
mini> :frob
unknown command ':frob' (try :help)
```

## What the checks test

- **store survives errors**: `runProgramWith` returns the store reached before an error. A failure usually means the stack is in the other order (`StateT` over `Either`).
- **fuel**: both examples in rule 3, exactly; the `OutOfFuel` position; the count restarting on each run. A failure usually means iterations aren't charged, or the count carries over between runs.
- **echo**: expression statements print only when `echo` is on; `print` always does. A failure usually means echo is read from the store instead of the `Reader`.
- **step commands**: `:quit`, `:q`, `:help`, `:env` (sorted, and the empty case), `:reset`, unknown commands, blank lines. A failure usually means input isn't trimmed, so `:env ` with a trailing space is missed.
- **step programs**: echoed values, a parse error report and a runtime error report, all three lines exactly. A failure usually means the position is printed twice, or the excerpt is missing.
- **:load**: a good file (output, then `loaded`), a missing file, a parse error on line 3, and a runtime error that keeps earlier variables (checked with `:env`). A failure usually means echo was left on for files, or the path is missing from the report.
- **output drained**: two commands in a row don't repeat output. A failure usually means `clearOutput` isn't applied.
- **the binary**: builds `app/Main.hs`, pipes a script into `mini`, and compares stdout exactly, prompts included. A failure usually means the prompt isn't flushed, or a newline follows it.

Stages 1 to 4 run first. Stage 4's checks go through `runProgram`, so they test your rewrite too: if one fails now, `exec`'s meaning changed.

The `:load` checks write their files under `build/tmp/`. The binary check pipes `tests/fixtures/session05.in` into `build/bin/mini`, and compares its output with `session05.out`.

## Run it by hand

The REPL (leave with `Ctrl-D` or `:quit`):

```
cabal run mini
```

Load a file first, or pipe input in:

```
cabal run mini -- examples/fact.mini
printf 'var x = 2\nx * 21\n' \
  | cabal run -v0 mini
```

Call the shell from ghci:

```
cabal repl
ghci> let run = runShell defaultConfig emptyStore
ghci> fst <$> run (step "var x = 1; print x + 1")
Continue ["2"]
```

Without cabal, the way `learn check` builds it, with the binary out of the object directory:

```
ghc --make -XGHC2024 -isrc \
  -outputdir build/obj \
  -o build/bin/mini app/Main.hs
```

On macOS's case-insensitive disk, `build/mini` and `build/Mini/` are the same name, and the link step fails.

## When it goes wrong

- **"No instance for ‘MonadState Store …’", or a type error a page long**: the stack type and the operation disagree. `K` on `exec` shows the type GHC inferred; compare it with `Interp`. A common cause is importing `get` from `Mini.State` instead of mtl.
- **The prompt appears after the output, or not at all**: `stdout` is line-buffered, so `putStr "mini> "` waits in the buffer for a newline. `hFlush stdout` after the prompt fixes it.
- **The REPL dies on a bad file**: `readFile` throws `IOException`. Catch it with `try` where you read, and turn it into an output line. Don't catch `SomeException`.
- **A long loop eats memory before the fuel runs out**: lazy state. Updating the count with `modify` stores a growing chain of unevaluated `+ 1`s. `Control.Monad.State.Strict` is strict in the (result, state) pair but not in the state's contents. `modify'` forces the new state, and a strict field (`steps :: !Int`) forces the count.
- **Variables vanish after an error**: the stack order. Write out what `runExceptT` and `runState` each return, outermost last.
- **Stepping through the shell**: ghci's debugger works on IO code too. `:break step`, run `main` in ghci, then `:step`.

## Go deeper

*Learn You a Haskell*: "Reader? Ugh, not this joke again.", "Tasteful stateful computations" and "Error error on the wall"; then "Files and streams", "Command line arguments" and "Exceptions"; then "Data.Map". Open them with `learn docs haskell`.

```
~/learn/docs/haskell/lyah/source_md/
  for-a-few-monads-more.md
  input-and-output.md
  modules.md
```

The base reference: `hFlush`, `isEOF` and `hSetBuffering`; `try` and `evaluate`; IO errors; `getArgs`.

```
~/learn/docs/haskell/base-4.22.0.0-docs/
  System-IO.html
  Control-Exception.html
  System-IO-Error.html
  System-Environment.html
```

mtl, transformers and containers have no offline HTML, but ghci's docs work offline, and so does `K` in nvim:

```
ghci> :doc modify
ghci> :info ExceptT
ghci> :browse Control.Monad.Reader
ghci> :doc Data.Map.Strict.alter
```

Real code to read. Once fetched, each repository lives under:

```
~/learn/projects/haskell/<name>/
```

- **shellcheck**: `checkScript` is the pure core. Its tests run it with `runIdentity` and a `mockedSystemInterface`, and `shellcheck.hs` is the IO shell.

  ```haskell
  checkScript
    :: Monad m
    => SystemInterface m -> CheckSpec -> m CheckResult
  ```

  ```
  src/ShellCheck/Checker.hs
  shellcheck.hs
  ```

- **pandoc**: one class, an IO instance and a pure instance. The class has `MonadError PandocError` as a superclass, and the pure instance uses the same `ExceptT`-over-state order as yours.

  ```
  src/Text/Pandoc/Class/PandocMonad.hs
  src/Text/Pandoc/Class/PandocIO.hs
  src/Text/Pandoc/Class/PandocPure.hs
  ```

- **purescript**: its REPL runner is a stack like yours, with haskeline on top. `Interactive/Types.hs` has its `data Command` and `PSCiState`.

  ```haskell
  runner = flip runReaderT config
         . flip evalStateT initialState
         . runInputT (setComplete completion settings)
  ```

  ```
  app/Command/REPL.hs
  src/Language/PureScript/Interactive/Types.hs
  ```

- **dhall-haskell**: a REPL written against `MonadState`, with haskeline.

  ```
  dhall/src/Dhall/Repl.hs
  ```

- **elm-compiler**: `toReport` turns parse errors into Elm's well-known messages. It's thousands of lines doing what your report does in five.

  ```
  compiler/src/Reporting/Error/Syntax.hs
  ```

Stretch goals (unchecked):

1. Line editing and history with **haskeline**, which is installed. Run the loop in `InputT Shell` with `getInputLine`, as PureScript and Dhall do. Keep `step` unchanged, so the checks still pass.
2. Make commands all-or-nothing behind an `:atomic on` setting: keep a copy of the store, and restore it on error. Which layer would you change if you did it with types instead?
3. Add `:time EXPR`, which reports the steps an expression used. Where does the count live, and which layer reads it?
