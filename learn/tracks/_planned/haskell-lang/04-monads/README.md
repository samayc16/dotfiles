# Stage 4 · Monads: statements, variables and State from scratch

At the end of this stage Mini has statements: `var`, assignment, `print` and `while` loops. A
program runs in an interpreter monad you write yourself, a `State` whose steps can fail. When a
step fails, it stops and keeps everything done up to that point.

## Where this shows up for real

Stage 3's parsers could only be glued together in a fixed shape. That's enough for expressions,
but real grammars sometimes have to look at what they just parsed to decide what comes next. A
SystemVerilog literal `8'hFF` allows hex digits only because of the `h`, and its value must fit the
`8` before it. In C, `x = 1` is fine but `x + 1 = 2` is "lvalue required". Mini has both kinds of
decision: `:=` needs a variable on its left, and a `;` may be left out after a `}`. `Monad` is
exactly the ability to choose the next computation from the result of the previous one.

The same class runs the interpreter. Statements change variables and produce output, which an
imperative language does by mutating memory. Haskell does it by passing the state along
explicitly, and `State s a` (a function `s -> (a, s)`) hides that plumbing behind `do`. Add
failure to each step and you have the shape of a real interpreter's core, or of a testbench model
that tracks state and can hit an error. Pandoc's pure document monad (`PandocPure`) is built from
these same pieces, and hadolint defines its own `State` for its lint rules. Writing `State` and the
error layer by hand here is what makes stage 5's library versions obvious instead of magic.

## What you'll learn

- **`>>=` and context-sensitive parsing:** the next parser can depend on the value just parsed, which `<*>` can't do.
- **What `do` desugars to:** every `x <- m` is `m >>= \x -> …`, so a `do` block is just nested lambdas.
- **`MonadFail`:** why a pattern like `(x : xs) <- p` in a `do` block needs an extra instance, and how to avoid needing it.
- **`Either` as a monad:** a chain of fallible steps without nested `case`s; the first `Left` stops the rest.
- **`State` from scratch:** threading a value through a computation, with `get`, `put` and `modify` as the only operations.
- **State with failure:** an `Either` inside a `State`, which is the transformer stage 5 gives you ready-made.
- **`traverse`, `mapM_`, `foldM`, `when`:** loops over effectful steps, written once and reused for every monad.

## Concepts, worked through

The snippets form `Monads.hs`; `runghc -XGHC2024 Monads.hs` prints the output at the end.

**A parser with `>>=`.** This parser fails with a message (`Left`). Its `Monad` instance runs the
first parser, takes its result `a`, and *calls a function on it* to get the next parser. That
function call is the difference from Applicative. Functor and Applicative can be defined in terms
of it:

```haskell
import Control.Monad (foldM)
import Data.Char (digitToInt, isHexDigit, toLower)
import Text.Read (readMaybe)

newtype P a = P { runP :: String -> Either String (a, String) }

instance Functor P where
  fmap f p = p >>= pure . f

instance Applicative P where
  pure a = P $ \s -> Right (a, s)
  pf <*> pa = do { f <- pf; a <- pa; pure (f a) }

instance Monad P where
  P p >>= k = P $ \s -> case p s of
    Left e -> Left e
    Right (a, rest) -> runP (k a) rest

failP :: String -> P a
failP msg = P (const (Left msg))

item :: P Char
item = P $ \s -> case s of
  c : rest -> Right (c, rest)
  [] -> Left "unexpected end of input"

digitsWhile :: (Char -> Bool) -> P String
digitsWhile ok = P $ \s -> Right (span ok s)
```

**Context-sensitive parsing.** A SystemVerilog sized literal is a width, a quote, a base and
digits. Which digits are legal depends on the base; whether the value is legal depends on the
width. Both decisions use values parsed earlier in the same `do` block:

```haskell
sized :: P (Int, Integer)
sized = do
  w <- read <$> digitsWhile (`elem` ['0' .. '9'])
  q <- item
  if q /= '\'' then failP "expected '" else pure ()
  base <- item
  radix <- case toLower base of
    'b' -> pure 2
    'd' -> pure 10
    'h' -> pure 16
    other -> failP ("unknown base " ++ show other)
  ds <- digitsWhile (\c -> isHexDigit c && digitToInt c < radix)
  let v = foldl (\acc d -> acc * toInteger radix + toInteger (digitToInt d)) 0 ds
  if v >= 2 ^ w then failP (show v ++ " does not fit in " ++ show w ++ " bits") else pure (w, v)
```

**What `do` means.** There are four rewrite rules, applied from the top:
`do { x <- m; rest }` is `m >>= \x -> do { rest }`, `do { m; rest }` is `m >> do { rest }`,
`do { let y = e; rest }` is `let y = e in do { rest }`, and `do { e }` is `e`. These two
definitions are the same program:

```haskell
pairDo, pairBind :: P (Char, Char)
pairDo = do
  a <- item
  _ <- item
  b <- item
  pure (a, b)
pairBind = item >>= \a -> item >>= \_ -> item >>= \b -> pure (a, b)
```

A pattern on the left of `<-` that can fail to match, such as `(x : xs) <- many p`, desugars to a
`case` whose other branch calls `fail`, so GHC demands `MonadFail` for your monad ("No instance for
‘MonadFail Parser’"). Bind a plain variable and pattern-match afterwards, or parse the pieces
separately (`x <- p; xs <- many p`).

**`State` from scratch.** A stateful computation is a function from the state before to a result
and the state after. `>>=` runs the first function, then feeds the new state to the second. That
is the "mutation" an imperative language does, made explicit and kept pure. Numbering the leaves
of a tree shows it: no counter variable anywhere, yet each leaf gets the next number.

```haskell
newtype State s a = State { runState :: s -> (a, s) }

instance Functor (State s) where
  fmap f m = m >>= pure . f
instance Applicative (State s) where
  pure a = State $ \s -> (a, s)
  mf <*> ma = do { f <- mf; a <- ma; pure (f a) }
instance Monad (State s) where
  State g >>= k = State $ \s -> let (a, s') = g s in runState (k a) s'

fresh :: State Int Int
fresh = State $ \n -> (n, n + 1)

data Tree = Leaf String | Node Tree Tree deriving (Show)

label :: Tree -> State Int [(Int, String)]
label (Leaf x) = do { n <- fresh; pure [(n, x)] }
label (Node l r) = (++) <$> label l <*> label r
```

**State whose steps can fail.** Put an `Either` *inside* the state computation. The `Monad`
instance runs a step; on `Left` it stops and returns the error, still inside `State`, so the
state at the moment of failure survives. That's this stage's `Interp`, here on an RPN calculator:

```haskell
newtype Calc a = Calc { runCalc :: State [Integer] (Either String a) }

instance Functor Calc where
  fmap f m = m >>= pure . f
instance Applicative Calc where
  pure = Calc . pure . Right
  mf <*> ma = do { f <- mf; a <- ma; pure (f a) }
instance Monad Calc where
  Calc m >>= k = Calc $ do
    r <- m
    case r of
      Left e -> pure (Left e)
      Right a -> runCalc (k a)

push :: Integer -> Calc ()
push x = Calc (State (\st -> (Right (), x : st)))

pop :: Calc Integer
pop = Calc $ State $ \st -> case st of
  x : rest -> (Right x, rest)
  [] -> (Left "stack underflow", [])

word :: String -> Calc ()
word "+" = do { b <- pop; a <- pop; push (a + b) }
word "*" = do { b <- pop; a <- pop; push (a * b) }
word w = maybe (Calc (pure (Left ("bad word " ++ w)))) push (readMaybe w)
```

**Loops for any monad.** `mapM_ f xs` runs `f` on each element in order and keeps only the
effects. `traverse f xs` keeps the results too, and fails as a whole if any step fails. `foldM` is
a `foldl` whose step can fail or use state, and `when c m` runs `m` only if `c`. They're defined
once for every `Monad`, so they work for `Maybe`, `Either`, `State`, your `Interp` and `IO` alike.

```haskell
main :: IO ()
main = do
  print (map (fmap fst . runP sized) ["4'b1010", "8'hFF", "12'd4095", "4'hFF", "4'q1"])
  print (runP pairDo "xyz!", runP pairBind "xyz!")
  print (runState (label (Node (Leaf "a") (Node (Leaf "b") (Leaf "c")))) 100)
  print (runState (runCalc (mapM_ word (words "3 4 + 5 *"))) [])
  print (runState (runCalc (mapM_ word (words "3 + 5"))) [])
  print (traverse readMaybe ["1", "2", "3"] :: Maybe [Int], traverse readMaybe ["1", "x"] :: Maybe [Int])
  print (foldM (\bal x -> if bal + x < 0 then Left ("overdrawn at " ++ show x) else Right (bal + x)) 10 [5, -12, -4 :: Int])
  mapM_ print [1, 2 :: Int]
```

```
[Right (4,10),Right (8,255),Right (12,4095),Left "255 does not fit in 4 bits",Left "unknown base 'q'"]
(Right (('x','z'),"!"),Right (('x','z'),"!"))
([(100,"a"),(101,"b"),(102,"c")],103)
(Right (),[35])
(Left "stack underflow",[])
(Just [1,2,3],Nothing)
Left "overdrawn at -4"
1
2
```

`3 + 5` fails at `+` with an empty stack: the `3` was already popped, and that state is what
comes back with the error.

| need | write | monad laws you rely on |
|---|---|---|
| next step depends on a result | `m >>= \x -> k x`, or `x <- m` in `do` | `pure a >>= k = k a`; `m >>= pure = m` |
| ignore a result | `m >> k`, or a bare `m` in `do` | associativity: regrouping `do` blocks changes nothing |
| state | `get`, `put`, `modify`, `gets`, `runState` | |
| state that can fail | `newtype M a = M (State s (Either e a))` | |
| loops | `mapM_`, `traverse`, `foldM`, `when`, `unless` | |

## Your task

New files: **`src/Mini/State.hs`** and **`src/Mini/Interp.hs`** (starters with `undefined`).
Additions to your own files: **`Syntax.hs`** (`Stmt`, `NotDeclared`), **`Parser/Core.hs`**
(`Monad`, `getPos`, `failAt`), **`Parser.hs`** (statements) and **`Pretty.hs`** (the new error's
message). Also rewrite `eval`'s nested `case`s as `do` blocks in the `Either` monad. That changes
no behaviour, and stage 2's checks keep you honest.

```haskell
-- Mini/Syntax.hs (add; import Mini.Token (Located))
data Stmt
  = VarDecl String Expr            -- var x = e
  | Assign String Expr             -- x := e
  | Print Expr                     -- print e
  | While Expr [Located Stmt]      -- while c { body }
  | ExprStmt Expr                  -- e
  deriving (Eq, Show)
-- EvalError gains:  | NotDeclared String

-- Mini/Parser/Core.hs (add)
instance Monad Parser
getPos :: Parser Pos                      -- position of the next token; consumes nothing
failAt :: Pos -> String -> Parser a       -- fails with Custom

-- Mini/Parser.hs (add)
stmt         :: Parser (Located Stmt)
program      :: Parser [Located Stmt]
parseProgram :: String -> Either ParseError [Located Stmt]

-- Mini/State.hs
newtype State s a = State { runState :: s -> (a, s) }
instance Functor (State s); instance Applicative (State s); instance Monad (State s)
get :: State s s;  put :: s -> State s ();  modify :: (s -> s) -> State s ()
gets :: (s -> a) -> State s a;  evalState :: State s a -> s -> a;  execState :: State s a -> s -> s

-- Mini/Interp.hs
data Store                                   -- your choice of fields; export only these:
emptyStore :: Store
vars       :: Store -> Env
printed    :: Store -> [String]              -- lines printed so far, oldest first
lookupVar  :: String -> Store -> Maybe Value
newtype Interp a = Interp { unInterp :: State Store (Either (Located EvalError) a) }
instance Functor Interp; instance Applicative Interp; instance Monad Interp
exec       :: Located Stmt -> Interp ()
runProgram :: Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)
```

1. **`Monad Parser`.** `p >>= k` runs `p`, then `k a` on the rest of the input, combining hints as `<*>` does. `getPos` returns the next token's position and consumes nothing. `failAt p r` fails with `Custom p r`, which wins over every other error (stage 3's Semigroup).
2. **Statement grammar.** Statements are labelled `statement`, and each one is located at its first token:

   ```
   program ::= stmts EOF
   stmts   ::= ε | stmt ';' stmts | stmt          a ';' may follow the last statement
             | whileStmt stmts                     no ';' needed after a '}'
   stmt    ::= 'var' IDENT '=' expr | 'print' expr | 'while' expr '{' stmts '}' | expr (':=' expr)?
   ```

   Parse `expr`, and if `:=` follows, the expression must be a `Var`. Otherwise fail with `failAt` at the statement's start: `only a variable can be assigned to`. Deciding what to accept from what was parsed is why this needs `Monad`, and so does the `;`-after-`}` rule.
3. **`State`**: `get` returns the state, `put` replaces it, `modify` applies a function, `gets f` is `f <$> get`. `evalState` and `execState` return the result and the final state respectively.
4. **`Interp`**: `>>=` runs a step; on `Left` it returns that error and doesn't run the rest; on `Right` it continues. The store at the moment of the error is kept.
5. **Executing.** `var x = e` evaluates `e` in the current variables and binds `x`, declaring it or redeclaring it. `x := e` fails with `NotDeclared x` if `x` was never declared; otherwise it evaluates `e` and updates `x`. `print e` appends `pretty` of the value to the printed lines. `e` evaluates and discards (stage 5's REPL will echo it). `while c { body }` evaluates `c` before every iteration; anything but a bool fails with `TypeMismatch BoolType v`. The body's statements run in order.
6. **Errors carry the position of the statement being executed.** Inside a loop that's the inner statement, not the `while`; a bad loop condition reports the `while`. Evaluation errors from stage 2 are wrapped with that position.
7. `runProgram st prog` runs the statements in order from `st` and returns the outcome and the final store, which includes everything done before an error.
8. `pretty (NotDeclared "y")` is `assignment to undeclared variable 'y' (declare it with var)`.

Example:

```
ghci> fmap (map unLoc) (parseProgram "while i < 3 { i := i + 1 } print i")
Right [While (Binary Lt (Var "i") (IntE 3)) [Located {pos = Pos {line = 1, col = 15}, unLoc = Assign "i" (Binary Add (Var "i") (IntE 1))}],Print (Var "i")]
ghci> either renderError (const "ok") (parseProgram "1 + 2 := 3")
"1:1: only a variable can be assigned to"
ghci> either renderError (const "ok") (parseProgram "print 1 print 2")
"1:9: expected operator, ';' or end of input, found 'print'"
```

Running `var n = 3;` / `while n > 0 {` / `print n;` / `n := n - z` / `}` (one statement per line) gives:

```
(Left (Located {pos = Pos {line = 4, col = 3}, unLoc = UnboundVariable "z"}), store)
printed store == ["3"],  lookupVar "n" store == Just (VInt 3)
```

The loop printed once, then failed on line 4, column 3: the assignment, not the `while`.

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| State | `get`/`put`/`modify`/`gets`; `evalState`/`execState`; laws on samples (`pure a >>= k`, associativity) | the old state passed on instead of the new one in `>>=` |
| Parser Monad | `>>=` threads input and hints; `getPos` consumes nothing; `failAt` errors win | `>>=` dropping the left side's hint |
| statement grammar | every statement form; `;` separators, trailing `;`, no `;` after `}`; nested loops; positions of inner statements | the `;` rule applied after every statement, or none |
| assignment target | `1 + 2 := 3` gives the custom error at 1:1; `x := 1` is an `Assign` | the check done after parsing the right side, so a later hint wins |
| statement errors | `print 1 print 2`, `while x { y := 1`, `var = 3` (position, found, one label) | statements not separated, or the wrong label |
| execution | var/assign/print/while on small programs: printed lines and final variables | output kept newest first, or `var` refusing to redeclare |
| errors keep the store | `NotDeclared`, a runtime error inside a loop, a non-bool condition: the error *and* the store before it | the store reset on error, or the wrong statement's position |
| Either refactor | stage 2's evaluation checks, unchanged | |

Stages 1 to 3 run first. Stage 4's tests reach `Interp` only through `runProgram`, because stage 5
changes how `Interp` is defined.

## Run it by hand

```
cabal repl
ghci> let Right prog = parseProgram "var i = 0; var acc = 1; while i < 5 { i := i + 1; acc := acc * 2 } print acc"
ghci> let (r, st) = runProgram emptyStore prog
ghci> (r, printed st, lookupVar "i" st)
(Right (),["32"],Just (VInt 5))
ghci> runState (traverse (\x -> modify (+ x) >> gets (* 2)) [1, 2, 3]) 0
([2,6,12],6)
```

(`let Right prog = …` is fine for experimenting in ghci; in code, match on both cases.)

## When it goes wrong

- **"No instance for ‘MonadFail Parser’" (or `Interp`).** A refutable pattern on the left of `<-`. Bind a variable and `case` on it.
- **Printed lines come out reversed.** Prepending is cheap, so keep the list newest-first inside `Store` if you like, but `printed` must reverse it.
- **A loop never ends in ghci.** A `while` whose body doesn't change the condition. ghci's `Ctrl-C` stops it; stage 5 adds a step budget. In compiled checks it's a timeout.
- **The error points at the `while`, not the inner statement.** The position is attached once at the top instead of in `exec` for each statement.
- **`Interp`'s instances type-check but sequence wrongly.** Write `>>=` first, define `fmap` and `<*>` through it (as `Calc` does), and test `runProgram` on a two-statement program before anything bigger. `K` on `unInterp` shows the type you're building.

## Go deeper

- *Learn You a Haskell*: `~/learn/docs/haskell/lyah/source_md/a-fistful-of-monads.md` ("The Monad type class", "do notation", "Monad laws") and `for-a-few-monads-more.md` ("Tasteful stateful computations", including "Stacks and stones", a stack in `State` like `Calc`, and "Error error on the wall"). `learn docs haskell`.
- Base reference: `~/learn/docs/haskell/base-4.22.0.0-docs/Control-Monad.html` (`foldM`, `when`, `unless`, `forM_`, `replicateM`), `Data-Traversable.html` (`traverse`, `mapAccumL`), `Control-Monad-Fail.html`. mtl's real `State` has the same operations: `ghci> :m + Control.Monad.State` then `:info State` and `:doc modify`.
- Real code, from `~/learn/projects/haskell/<name>` once fetched:
  - **pandoc**: `src/Text/Pandoc/Class/PandocPure.hs` defines `newtype PandocPure a = PandocPure { unPandocPure :: ExceptT PandocError (StateT CommonState (State PureState)) a }`. That's your `Interp`'s idea (failure on top of state) assembled from library parts, used to run document conversions with no IO at all.
  - **hadolint**: `src/Hadolint/Rule.hs` declares its own `data State a` for rules that remember earlier Dockerfile instructions (`emptyState`, `modify`). It's a hand-rolled state for one job, as yours is.
  - **shellcheck**: `src/ShellCheck/Parser.hs` is written in Parsec's monad. The classic context-sensitive case is `readHereDoc`: it reads a heredoc's delimiter (`endToken`), and `readPendingHereDocs` later reads lines until that same string comes back. A grammar can't say that; a `do` block can.
- Stretch goals (unchecked):
  1. Add `if c { … } else { … }` as a statement. The keyword `if` already starts an expression, so after `if expr` decide from the next token which one you're in. Where does `Monad` earn its keep?
  2. Write `instance MonadFail Parser` that fails with a `Custom` error at the current position. Which `do` blocks become shorter, and what error does a pattern failure produce?
  3. Make `Store` keep a count of statements executed, and add a `steps` query to `Interp`. Stage 5 turns this into a step budget.
