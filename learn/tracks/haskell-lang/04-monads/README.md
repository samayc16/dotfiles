# Stage 4 · Monads and State

At the end of this stage Mini has statements: `var`, assignment, `print` and `while` loops. A program runs in an interpreter monad you write yourself: a `State` whose steps can fail. When a step fails, the program stops and keeps everything done up to that point.

## Where this shows up for real

Stage 3's parsers could only be glued together in a fixed shape. That's enough for expressions, but real grammars sometimes have to look at what they just parsed to decide what comes next.

A SystemVerilog literal `8'hFF` allows hex digits only because of the `h`, and its value must fit the `8` before it. In C, `x = 1` is fine but `x + 1 = 2` is "lvalue required". Mini has both kinds of decision: `:=` needs a variable on its left, and a `;` may be left out after a `}`. `Monad` is exactly the ability to choose the next computation from the result of the previous one.

The same class runs the interpreter. Statements change variables and produce output, which an imperative language does by mutating memory. Haskell passes the state along explicitly instead, and `State s a` (a function `s -> (a, s)`) hides that plumbing behind `do`.

Add failure to each step and you have the shape of a real interpreter's core, or of a testbench model that tracks state and can hit an error. Pandoc's pure document monad is built from these same pieces, and hadolint defines its own `State` for its lint rules. Writing `State` and the error layer by hand here makes stage 5's library versions obvious instead of magic.

## What you'll learn

- **`>>=` and context-sensitive parsing**: the next parser can depend on the value just parsed, which `<*>` can't do.
- **What `do` desugars to**: every `x <- m` is `m >>= \x -> …`, so a `do` block is just nested lambdas.
- **`MonadFail`**: why a pattern like `(x : xs) <- p` in a `do` block needs an extra instance, and how to avoid needing it.
- **`Either` as a monad**: a chain of fallible steps without nested `case`s. The first `Left` stops the rest.
- **`State` from scratch**: threading a value through a computation, with `get`, `put` and `modify` as the only operations.
- **State with failure**: an `Either` inside a `State`. It's the transformer stage 5 gives you ready-made.
- **`traverse`, `mapM_`, `foldM`, `when`**: loops over effectful steps, written once and reused for every monad.

## Concepts, worked through

The snippets form `Monads.hs`, and its output is at the end. Run it with:

```
runghc -XGHC2024 Monads.hs
```

### A parser with >>=

This parser fails with a message (`Left`). Its `Monad` instance runs the first parser, takes its result `a`, and *calls a function on it* to get the next parser. That function call is the difference from `Applicative`. `Functor` and `Applicative` can then be defined in terms of it.

```haskell
import Control.Monad (foldM)
import Data.Char (digitToInt, isHexDigit, toLower)
import Text.Read (readMaybe)

newtype P a = P
  {runP :: String -> Either String (a, String)}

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

while :: (Char -> Bool) -> P String
while ok = P $ \s -> Right (span ok s)
```

### Context-sensitive parsing

A SystemVerilog sized literal is a width, a quote, a base and digits. Which digits are legal depends on the base. Whether the value is legal depends on the width. Both decisions use values parsed earlier in the same `do` block.

```haskell
sized :: P (Int, Integer)
sized = do
  w <- read <$> while (`elem` ['0' .. '9'])
  q <- item
  if q /= '\'' then failP "expected '" else pure ()
  base <- item
  radix <- case toLower base of
    'b' -> pure 2
    'd' -> pure 10
    'h' -> pure 16
    other -> failP ("unknown base " ++ show other)
  ds <- while (\c -> isHexDigit c && digitToInt c < radix)
  let v = foldl (step radix) 0 ds
  if v >= 2 ^ w then failP (tooWide v w) else pure (w, v)
  where
    step r acc d =
      acc * toInteger r + toInteger (digitToInt d)

tooWide :: Integer -> Int -> String
tooWide v w =
  show v ++ " does not fit in " ++ show w ++ " bits"
```

### What do means

There are four rewrite rules, applied from the top:

```
do { x <- m; rest }     = m >>= \x -> do { rest }
do { m; rest }          = m >> do { rest }
do { let y = e; rest }  = let y = e in do { rest }
do { e }                = e
```

These two definitions are the same program:

```haskell
pairDo, pairBind :: P (Char, Char)
pairDo = do
  a <- item
  _ <- item
  b <- item
  pure (a, b)
pairBind =
  item >>= \a -> item >>= \_ -> item >>= \b -> pure (a, b)
```

A pattern on the left of `<-` that can fail to match, such as `(x : xs) <- many p`, desugars to a `case` whose other branch calls `fail`. So GHC demands `MonadFail` for your monad ("No instance for ‘MonadFail Parser’"). Bind a plain variable and pattern-match afterwards, or parse the pieces separately: `x <- p; xs <- many p`.

### State from scratch

A stateful computation is a function from the state before to a result and the state after. `>>=` runs the first function, then feeds the new state to the second. That's the "mutation" an imperative language does, made explicit and kept pure.

Numbering the leaves of a tree shows it: there's no counter variable anywhere, yet each leaf gets the next number.

```haskell
newtype State s a = State {runState :: s -> (a, s)}

instance Functor (State s) where
  fmap f m = m >>= pure . f

instance Applicative (State s) where
  pure a = State $ \s -> (a, s)
  mf <*> ma = do { f <- mf; a <- ma; pure (f a) }

instance Monad (State s) where
  State g >>= k = State $ \s ->
    let (a, s') = g s in runState (k a) s'

fresh :: State Int Int
fresh = State $ \n -> (n, n + 1)

data Tree = Leaf String | Node Tree Tree

label :: Tree -> State Int [(Int, String)]
label (Leaf x) = do { n <- fresh; pure [(n, x)] }
label (Node l r) = (++) <$> label l <*> label r
```

### State whose steps can fail

Put an `Either` *inside* the state computation. The `Monad` instance runs a step. On `Left` it stops and returns the error, still inside `State`, so the state at the moment of failure survives. That's this stage's `Interp`, shown here on an RPN calculator:

```haskell
newtype Calc a = Calc
  {runCalc :: State [Integer] (Either String a)}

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
word w = maybe (bad w) push (readMaybe w)
  where
    bad x = Calc (pure (Left ("bad word " ++ x)))

calc :: String -> (Either String (), [Integer])
calc src = runState (runCalc (mapM_ word (words src))) []
```

### Loops for any monad

`mapM_ f xs` runs `f` on each element in order and keeps only the effects. `traverse f xs` keeps the results too, and fails as a whole if any step fails. `foldM` is a `foldl` whose step can fail or use state. `when c m` runs `m` only if `c` holds.

They're defined once for every `Monad`, so they work for `Maybe`, `Either`, `State`, your `Interp` and `IO` alike.

```haskell
withdraw :: Int -> Int -> Either String Int
withdraw bal x
  | bal + x < 0 = Left ("overdrawn at " ++ show x)
  | otherwise = Right (bal + x)

main :: IO ()
main = do
  let lits = ["4'b1010", "8'hFF", "4'hFF", "4'q1"]
  mapM_ (print . fmap fst . runP sized) lits
  print (runP pairDo "xyz!", runP pairBind "xyz!")
  let t = Node (Leaf "a") (Node (Leaf "b") (Leaf "c"))
  print (runState (label t) 100)
  print (calc "3 4 + 5 *")
  print (calc "3 + 5")
  print (traverse readMaybe ["1", "2"] :: Maybe [Int])
  print (traverse readMaybe ["1", "x"] :: Maybe [Int])
  print (foldM withdraw 10 [5, -12, -4])
  mapM_ print [1, 2 :: Int]
```

Output:

```
Right (4,10)
Right (8,255)
Left "255 does not fit in 4 bits"
Left "unknown base 'q'"
(Right (('x','z'),"!"),Right (('x','z'),"!"))
([(100,"a"),(101,"b"),(102,"c")],103)
(Right (),[35])
(Left "stack underflow",[])
Just [1,2]
Nothing
Left "overdrawn at -4"
1
2
```

`3 + 5` fails at `+` with an empty stack. The `3` was already popped, and that state is what comes back with the error.

### Summary

- **The next step depends on a result**: `m >>= \x -> k x`, or `x <- m` in `do`. Laws: `pure a >>= k` is `k a`, and `m >>= pure` is `m`.
- **Ignore a result**: `m >> k`, or a bare `m` in `do`. Associativity means regrouping `do` blocks changes nothing.
- **State**: `get`, `put`, `modify`, `gets`, `runState`.
- **State that can fail**: `newtype M a = M (State s (Either e a))`.
- **Loops**: `mapM_`, `traverse`, `foldM`, `when`, `unless`.

## Your task

New files: **`src/Mini/State.hs`** and **`src/Mini/Interp.hs`**, as starters with `undefined`.

Additions to your own files:

- **`Syntax.hs`**: `Stmt`, and `NotDeclared` in `EvalError`.
- **`Parser/Core.hs`**: the `Monad` instance, `getPos`, `failAt`.
- **`Parser.hs`**: statements.
- **`Pretty.hs`**: the new error's message.

Also rewrite `eval`'s nested `case`s as `do` blocks in the `Either` monad. That changes no behaviour, and stage 2's checks keep you honest.

```haskell
-- Mini/Syntax.hs: add, with
-- import Mini.Token (Located)
data Stmt
  = VarDecl String Expr        -- var x = e
  | Assign String Expr         -- x := e
  | Print Expr                 -- print e
  | While Expr [Located Stmt]  -- while c { body }
  | ExprStmt Expr              -- e
  deriving (Eq, Show)

-- EvalError gains:
--   | NotDeclared String
```

```haskell
-- Mini/Parser/Core.hs: add
instance Monad Parser

-- position of the next token; consumes nothing
getPos :: Parser Pos

-- fails with Custom
failAt :: Pos -> String -> Parser a
```

```haskell
-- Mini/Parser.hs: add
stmt :: Parser (Located Stmt)
program :: Parser [Located Stmt]
parseProgram
  :: String -> Either ParseError [Located Stmt]
```

```haskell
-- Mini/State.hs
newtype State s a = State {runState :: s -> (a, s)}

instance Functor (State s)
instance Applicative (State s)
instance Monad (State s)

get :: State s s
put :: s -> State s ()
modify :: (s -> s) -> State s ()
gets :: (s -> a) -> State s a
evalState :: State s a -> s -> a
execState :: State s a -> s -> s
```

```haskell
-- Mini/Interp.hs
-- Store's fields are your choice; export only these:
data Store
emptyStore :: Store
vars :: Store -> Env
printed :: Store -> [String]  -- oldest first
lookupVar :: String -> Store -> Maybe Value

newtype Interp a = Interp
  { unInterp ::
      State Store (Either (Located EvalError) a) }

instance Functor Interp
instance Applicative Interp
instance Monad Interp

exec :: Located Stmt -> Interp ()
runProgram
  :: Store -> [Located Stmt]
  -> (Either (Located EvalError) (), Store)
```

1. **`Monad Parser`.** `p >>= k` runs `p`, then `k a` on the rest of the input, combining hints as `<*>` does. `getPos` returns the next token's position and consumes nothing. `failAt p r` fails with `Custom p r`, which wins over every other error (stage 3's Semigroup).
2. **Statement grammar.** Statements are labelled `statement`, and each one is located at its first token.

   ```
   program ::= stmts EOF
   stmts   ::= ε
             | stmt ';' stmts
             | stmt
             | whileStmt stmts
   stmt    ::= 'var' IDENT '=' expr
             | 'print' expr
             | 'while' expr '{' stmts '}'
             | expr (':=' expr)?
   ```

   A `;` may follow the last statement. None is needed after a `}`.
3. **Assignment targets.** Parse `expr`. If `:=` follows, the expression must be a `Var`; otherwise fail with `failAt` at the statement's start, with the reason `only a variable can be assigned to`. Deciding what to accept from what was already parsed is why this needs `Monad`. The `;`-after-`}` rule needs it too.
4. **State.** `get` returns the state, `put` replaces it, `modify` applies a function, and `gets f` is `f <$> get`. `evalState` returns the result and `execState` the final state.
5. **Interp.** `>>=` runs a step. On `Left` it returns that error and doesn't run the rest; on `Right` it continues. The store at the moment of the error is kept.
6. **Executing statements.**
   - `var x = e` evaluates `e` in the current variables and binds `x`, declaring or redeclaring it.
   - `x := e` fails with `NotDeclared x` if `x` was never declared. Otherwise it evaluates `e` and updates `x`.
   - `print e` appends `pretty` of the value to the printed lines.
   - `e` evaluates and discards. Stage 5's REPL will echo it.
   - `while c { body }` evaluates `c` before every iteration and runs the body's statements in order. A condition that isn't a bool fails with `TypeMismatch BoolType v`.
7. **Error positions.** An error carries the position of the statement being executed. Inside a loop that's the inner statement, not the `while`; a bad loop condition reports the `while`. Evaluation errors from stage 2 are wrapped with that position.
8. **runProgram.** `runProgram st prog` runs the statements in order from `st`. It returns the outcome and the final store, which includes everything done before an error.
9. **The message.** `pretty (NotDeclared "y")` is `assignment to undeclared variable 'y'`.

Examples. The tree is reformatted to fit:

```
ghci> let src = "while i < 3 { i := i + 1 } print i"
ghci> fmap (map unLoc) (parseProgram src)
Right
  [ While (Binary Lt (Var "i") (IntE 3))
      [ Located (Pos 1 15)
          (Assign "i" (Binary Add (Var "i") (IntE 1))) ]
  , Print (Var "i") ]
```

```
ghci> let see = either renderError (const "ok")
ghci> putStrLn (see (parseProgram "1 + 2 := 3"))
1:1: only a variable can be assigned to
ghci> putStrLn (see (parseProgram "print 1 print 2"))
1:9: expected operator, ';' or end of input, found 'print'
```

Running this program:

```
var n = 3;
while n > 0 {
  print n;
  n := n - z
}
```

gives this result and store:

```
result:   Left (Located (Pos 4 3) (UnboundVariable "z"))
printed:  ["3"]
n:        Just (VInt 3)
```

The loop printed once, then failed on line 4, column 3: the assignment, not the `while`.

## What the checks test

- **State**: `get`, `put`, `modify` and `gets`; `evalState` and `execState`; laws on samples (`pure a >>= k`, associativity). A failure usually means `>>=` passes on the old state instead of the new one.
- **Parser Monad**: `>>=` threads input and hints; `getPos` consumes nothing; `failAt` errors win. A failure usually means `>>=` drops the left side's hint.
- **statement grammar**: every statement form; `;` separators, a trailing `;`, no `;` after `}`; nested loops; positions of inner statements. A failure usually means the `;` rule is applied after every statement, or after none.
- **assignment target**: `1 + 2 := 3` gives the custom error at 1:1, and `x := 1` is an `Assign`. A failure usually means the check runs after parsing the right side, so a later hint wins.
- **statement errors**: `print 1 print 2`, `while x { y := 1` and `var = 3`, checking position, found token and one label. A failure usually means statements aren't separated, or the wrong label is used.
- **execution**: `var`, assignment, `print` and `while` on small programs, checking printed lines and final variables. A failure usually means output is kept newest first, or `var` refuses to redeclare.
- **errors keep the store**: `NotDeclared`, a runtime error inside a loop, a non-bool condition, checking the error *and* the store before it. A failure usually means the store was reset on error, or the wrong statement's position was used.
Stages 1 to 3 run first, and stage 2's evaluation checks keep your `Either` refactor honest.

Stage 4 has two test programs. `tests/Stage04State.hs` needs only `Mini.State`, so the **State** check runs as soon as that file compiles. `tests/Stage04.hs` needs everything else, and reports `✗ tests/Stage04.hs builds` until `Stmt` and the parser additions exist.

Stage 4's tests reach `Interp` only through `runProgram`, because stage 5 changes how `Interp` is defined.

## Run it by hand

```
cabal repl
```

```
ghci> :{
let src = unlines
      [ "var i = 0; var acc = 1;"
      , "while i < 5 { i := i + 1; acc := acc * 2 }"
      , "print acc" ]
:}
ghci> let Right prog = parseProgram src
ghci> let (r, st) = runProgram emptyStore prog
ghci> (r, printed st, lookupVar "i" st)
(Right (),["32"],Just (VInt 5))
```

Your `State` works with the standard loops:

```
ghci> let step x = modify (+ x) >> gets (* 2)
ghci> runState (traverse step [1, 2, 3]) 0
([2,6,12],6)
```

`let Right prog = …` is fine for experimenting in ghci. In code, match on both cases.

## When it goes wrong

- **"No instance for ‘MonadFail Parser’"** (or `Interp`): a refutable pattern on the left of `<-`. Bind a variable and `case` on it.
- **Printed lines come out reversed**: prepending is cheap, so keep the list newest first inside `Store` if you like, but `printed` must reverse it.
- **A loop never ends in ghci**: a `while` whose body doesn't change its condition. `Ctrl-C` stops it, and stage 5 adds a step budget. In compiled checks it's a timeout.
- **The error points at the `while`, not the inner statement**: the position is attached once at the top, instead of in `exec` for each statement.
- **`Interp`'s instances type-check but sequence wrongly**: write `>>=` first, define `fmap` and `<*>` through it (as `Calc` does), and test `runProgram` on a two-statement program before anything bigger. `K` on `unInterp` shows the type you're building.

## Go deeper

*Learn You a Haskell*: "The Monad type class", "do notation" and "Monad laws" in the first chapter. In the second, "Tasteful stateful computations" (its "Stacks and stones" is a stack in `State`, like `Calc`) and "Error error on the wall". Open them with `learn docs haskell`.

```
~/learn/docs/haskell/lyah/source_md/
  a-fistful-of-monads.md
  for-a-few-monads-more.md
```

The base reference: `foldM`, `when`, `unless`, `forM_` and `replicateM`, then `traverse` and `mapAccumL`, then `MonadFail`.

```
~/learn/docs/haskell/base-4.22.0.0-docs/
  Control-Monad.html
  Data-Traversable.html
  Control-Monad-Fail.html
```

mtl's real `State` has the same operations. In ghci, load it with `:m + Control.Monad.State`, then try `:info State` and `:doc modify`.

Real code to read. Once fetched, each repository lives under:

```
~/learn/projects/haskell/<name>/
```

- **pandoc**: `PandocPure` is your `Interp`'s idea, failure on top of state, assembled from library parts and used to convert documents with no IO at all:

  ```haskell
  newtype PandocPure a = PandocPure
    { unPandocPure ::
        ExceptT PandocError
          (StateT CommonState (State PureState)) a }
  ```

  ```
  src/Text/Pandoc/Class/PandocPure.hs
  ```

- **hadolint**: declares its own `data State a` for rules that remember earlier Dockerfile instructions (`emptyState`, `modify`). It's a hand-rolled state for one job, as yours is.

  ```
  src/Hadolint/Rule.hs
  ```

- **shellcheck**: written in Parsec's monad. The classic context-sensitive case is `readHereDoc`: it reads a heredoc's delimiter (`endToken`), and `readPendingHereDocs` later reads lines until that same string comes back. A grammar can't say that; a `do` block can.

  ```
  src/ShellCheck/Parser.hs
  ```

Stretch goals (unchecked):

1. Add `if c { … } else { … }` as a statement. The keyword `if` already starts an expression, so after `if expr`, decide from the next token which one you're in. Where does `Monad` earn its keep?
2. Write `instance MonadFail Parser` that fails with a `Custom` error at the current position. Which `do` blocks get shorter, and what error does a pattern failure produce?
3. Make `Store` count the statements executed, and add a `steps` query to `Interp`. Stage 5 turns this into a step budget.
