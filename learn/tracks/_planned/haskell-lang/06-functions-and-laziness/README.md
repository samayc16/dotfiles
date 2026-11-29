# Stage 6 · Functions and laziness: closures, knot-tying and your own QuickCheck

At the end of this stage Mini has lambdas, function application, closures and recursion
(`let rec`, `def`). A property tester you write yourself checks that `parseExpr (pretty e) ==
Right e` holds for thousands of random programs, and shrinks any failure to a small example.

## Where this shows up for real

A function value in an interpreter is a **closure**: the function's code plus the environment it
was created in. That's why `x` inside `\y -> x + y` means the `x` that existed when the lambda was
written, not whatever `x` is in scope when it's called. Dhall's evaluator says this in one line,
`data Closure a = Closure !Text !(Environment a) !(Expr Void a)`. Recursion is the interesting
part: a recursive function's closure must contain an environment that contains the closure. An
interpreter in C allocates the closure first and patches the pointer afterwards, which is a
mutation. In Haskell a lazy `let` can define a value in terms of itself, so the environment and
the closure are built in one definition. This is called *tying the knot*.

The same laziness runs Clash, which compiles Haskell to hardware. There a signal is
`data Signal dom a = a :- Signal dom a`, an infinite lazy stream of values, one per clock cycle,
and a register is a stream with one value put in front. Your FSM-as-a-cyclic-structure example
below is the same trick at small scale.

The last piece is testing. You know constrained-random verification: generate stimulus, check a
property, and when it fails, cut the failing case down until a human can read it. QuickCheck
brought that idea to Haskell in 1999, and Haskell projects still test this way. ShellCheck's
parser is full of `prop_` tests run by QuickCheck's `quickCheckAll`. QuickCheck isn't installed
here, so you write the core of it: a generator monad, an `Arbitrary` class, a runner and greedy
shrinking. Then you point it at the strongest test a parser and printer pair has, the round trip.

## What you'll learn

- **Closures and lexical scope:** a function value carries the environment it was made in.
- **Currying in your own language:** `\x y -> e` is two nested one-argument functions, so partial application comes for free.
- **Tying the knot:** a lazy definition that refers to itself builds a cyclic structure with no mutation.
- **Infinite lists:** the producer describes all of it, and the consumer decides how much gets built.
- **Hand-written `Eq` and `Show` (`showsPrec`):** why derived instances would never finish on a value that contains itself.
- **`deriving newtype`:** a new type that borrows a monad's instances, so `Gen` is `ReaderT Int (State Seed)` with a name of its own.
- **Generators:** random structured data built with `Applicative` and `Monad`, kept finite by `sized`.
- **Shrinking:** greedy search over a lazy list of smaller candidates, and why it finds a *local* minimum.

## Concepts, worked through

The snippets form `Laziness.hs`; `runghc -XGHC2024 Laziness.hs` prints the output at the end.

**Closures.** Each function in `scalers` was created with a different `k` and keeps it. Mini's
`VClosure env x body` is this, written as data: the parameter, the body, and the environment to
evaluate the body in.

```haskell
import Control.Monad.State.Strict (State, evalState, get, put)
import Data.List (find)

scalers :: [Int -> Int]
scalers = [\x -> x * k | k <- [1, 2, 3]]
```

**Tying the knot.** Three states of a traffic light, each pointing at the next, defined in terms
of each other. Nothing is evaluated until it's needed, so the cycle costs three cells of memory.
`iterate next red` walks it forever, and `take 5` decides how far.

```haskell
data Light = Light { colour :: String, next :: Light }

red, green, yellow :: Light
red = Light "red" green
green = Light "green" yellow
yellow = Light "yellow" red
```

A self-reference has to sit under a constructor or a lambda: `Light "red" green` produces a `Light`
before it needs `green`. `let x = x + 1` needs `x` to produce `x`; compiled code reports
`<<loop>>` and ghci hangs. That's why Mini's `LetRec` can only bind a *function*: its constructor,
`LetRec f x body e`, has a parameter built in, so a non-function `let rec` can't even be written
down.

**Infinite lists.** `fibs` is defined in terms of itself, shifted by one. `primes` filters an
infinite list with an infinite list of filters. Both are fine as long as the consumer takes a
finite part.

```haskell
fibs :: [Integer]
fibs = 0 : 1 : zipWith (+) fibs (drop 1 fibs)

primes :: [Int]
primes = sieve [2 ..] where sieve (p : xs) = p : sieve [x | x <- xs, x `mod` p /= 0]
```

**Borrowing instances with `deriving newtype`.** `Counter` is a `State Int` with a different name.
`deriving newtype` tells GHC to reuse the wrapped type's `Functor`, `Applicative` and `Monad`
instances, with no code written. Your `Gen` is `newtype Gen a = Gen (ReaderT Int (State Seed) a)`:
a size to read and a seed to thread. You get its instances the same way, from the transformers you
met in stage 5.

```haskell
newtype Counter a = Counter (State Int a)
  deriving newtype (Functor, Applicative, Monad)

tick :: Counter Int
tick = Counter (do { n <- get; put (n + 1); pure n })

runCounter :: Counter a -> a
runCounter (Counter m) = evalState m 0
```

**Greedy shrinking.** A sort that silently drops duplicates fails the property "the output is as
long as the input". `smaller` lists candidates one step smaller: drop one element, or replace one
with 0. `minimise` repeatedly takes the *first* candidate that still fails. `find` stops at the
first hit, and the candidate list is lazy, so the rest are never built.

```haskell
buggySort :: [Int] -> [Int]
buggySort [] = []
buggySort (p : xs) = buggySort [x | x <- xs, x < p] ++ [p] ++ buggySort [x | x <- xs, x > p]

smaller :: [Int] -> [[Int]]
smaller xs = [take i xs ++ drop (i + 1) xs | i <- [0 .. length xs - 1]]
  ++ [take i xs ++ [0] ++ drop (i + 1) xs | i <- [0 .. length xs - 1], xs !! i /= 0]

minimise :: ([Int] -> Bool) -> [Int] -> [Int]
minimise ok xs = maybe xs (minimise ok) (find (not . ok) (smaller xs))

main :: IO ()
main = do
  print (map ($ 10) scalers)
  print (map colour (take 5 (iterate next red)))
  print (take 10 fibs, takeWhile (< 30) primes, fibs !! 100)
  print (runCounter ((,,) <$> tick <*> tick <*> tick))
  let prop xs = length (buggySort xs) == length xs
  print (prop [3, 1, 2], prop [5, 3, 9, 3, 7], minimise prop [5, 3, 9, 3, 7])
```

```
[10,20,30]
["red","green","yellow","red","green"]
([0,1,1,2,3,5,8,13,21,34],[2,3,5,7,11,13,17,19,23,29],354224848179261915075)
(0,1,2)
(True,False,[3,3])
```

The search stops at `[3,3]`, though `[0,0]` is smaller: every single step from `[3,3]` (drop one,
or zero one) passes. Greedy shrinking finds a local minimum, and how good it is depends on what the
shrinker offers. QuickCheck's `shrinkIntegral` offers `n - 1` among its candidates for this
reason.

Two gotchas. `show red` would never finish if `Light` derived `Show`, because the output is
infinite, and `red == red` with a derived `Eq` would never return. A recursive Mini closure is
exactly such a value, hence the hand-written instances below. And `sieve` above has no `[]` case;
`-Wall` flags it, and it's safe only because the input is infinite.

## Your task

Extend your own files: **`Syntax.hs`**, **`Eval.hs`**, **`Pretty.hs`**, **`Parser.hs`** and
**`Interp.hs`**. Write **`src/Mini/Check.hs`** and **`src/Mini/Check/Expr.hs`** (starters).
Provided: **`src/Mini/Check/Random.hs`**, SplitMix64, the generator QuickCheck uses through the
splitmix package: `Seed`, `mkSeed :: Word64 -> Seed`, `nextWord64 :: Seed -> (Word64, Seed)`.

```haskell
-- Mini/Syntax.hs (add)
Expr:      | Lam String Expr | App Expr Expr
           | LetRec String String Expr Expr     -- let rec f x = body in e
Value:     | VClosure Env String Expr           -- remove `deriving (Eq, Show)` from Value; write both by hand
Type:      | FunType
EvalError: | NotAFunction Value
Stmt:      | Def String [String] Expr           -- def f x y = body   (at least one parameter)

-- Mini/Eval.hs (add)
apply :: Value -> Value -> Either EvalError Value

-- Mini/Check.hs
newtype Gen a = Gen (ReaderT Int (State Seed) a) deriving newtype (Functor, Applicative, Monad)
runGen        :: Gen a -> Int -> Seed -> (a, Seed)       -- size, seed
sample        :: Int -> Word64 -> Gen a -> [a]           -- size, seed; an infinite list
chooseInteger :: (Integer, Integer) -> Gen Integer
chooseInt     :: (Int, Int) -> Gen Int
elements      :: [a] -> Gen a
oneof         :: [Gen a] -> Gen a
frequency     :: [(Int, Gen a)] -> Gen a
sized         :: (Int -> Gen a) -> Gen a
resize        :: Int -> Gen a -> Gen a
vectorOf      :: Int -> Gen a -> Gen [a]
listOf        :: Gen a -> Gen [a]
class Arbitrary a where { arbitrary :: Gen a; shrink :: a -> [a]; shrink _ = [] }
instance Arbitrary Bool; Int; Integer; Arbitrary a => [a]
shrinkIntegral :: Integral a => a -> [a]
shrinkList     :: (a -> [a]) -> [a] -> [[a]]
data Args = Args { numTests :: Int, maxSize :: Int, maxShrinks :: Int, seed :: Word64 }
stdArgs :: Args                                            -- 100, 30, 1000, 1
data Result = Passed Int | Failed { afterTests :: Int, shrinks :: Int, counterexample :: String }
  deriving (Eq, Show)
checkWith  :: Show a => Args -> Gen a -> (a -> [a]) -> (a -> Bool) -> Result
quickCheck :: (Arbitrary a, Show a) => (a -> Bool) -> IO Bool

-- Mini/Check/Expr.hs
genExpr        :: Gen Expr
shrinkExpr     :: Expr -> [Expr]
roundTrips     :: (Expr -> String) -> Expr -> Bool           -- \printer e -> parseExpr (printer e) == Right e
prop_roundTrip :: Expr -> Bool                               -- roundTrips pretty
```

Mini:

1. `Lam x body` evaluates to `VClosure env x body`, capturing the *current* environment. `App f a` evaluates `f`, then `a`, then `apply`s. `apply (VClosure env x body) v` evaluates `body` in `env` with `x` bound to `v`; applying anything else fails with `NotAFunction v`.
2. `LetRec f x body e` evaluates `e` in an environment where `f` is a closure over *that same* environment. Build it with one self-referential `let`. `def f x y = body` binds `f` the same way, capturing the variables at the time of the `def`.
3. Grammar additions: `'\' IDENT+ '->' expr` and `'let' 'rec' IDENT IDENT+ '=' expr 'in' expr` at the `expr` level, and `def IDENT IDENT+ '=' expr` as a statement. `unary` now ends in `app ::= atom atom*`, with each argument labelled `argument`. So `f x y` is `App (App f x) y`, `\x y -> b` is `Lam "x" (Lam "y" b)`, `let rec f x y = b in e` is `LetRec "f" "x" (Lam "y" b) e`, `-f x` is `Unary Neg (App f x)`, and `f -1` is `f - 1`, as in Haskell.
4. Printing: application is level 7, with the function printed at 7 and the argument at 8 (`f x (g y)`, `(-x) y`). `Lam` and `LetRec` are level 0, like `Let`: `\x -> body` and `let rec f x = body in e`. `pretty` of a closure is `<function>`, of `FunType` is `function`, and of `NotAFunction v` is `cannot call V: it is not a function`.
5. `==`/`!=` with a function on the left fail with `TypeMismatch IntType` and that function. `Eq Value`: ints and bools compare as before; closures are never equal. `Show Value` uses `showsPrec`, so `show (Just (VInt (-3)))` is `Just (VInt (-3))`, and a closure shows as `<closure>`. Both must terminate on recursive closures.

The property tester (exact, because the checks compare outputs):

6. `chooseInteger (lo, hi)` (in either order) takes one `nextWord64` result `w` and returns `lo + toInteger w `mod` (hi - lo + 1)`. `chooseInt` goes through it. `elements` and `oneof` pick an index with `chooseInt (0, n - 1)`. `frequency` draws `k` in `[1, total]` and takes the first entry whose running total of weights reaches `k`. `listOf g` draws a length from `0` to the size, then uses `vectorOf`. `sample size seed g` is the infinite list of results, each continuing from the previous seed: `take 5 (sample 10 7 (chooseInt (1, 6))) == [4,1,1,4,5]`.
7. `Arbitrary`: `Bool` is `elements [False, True]` and shrinks `True` to `[False]`. `Int` and `Integer` are uniform in `[-size, size]` and shrink with `shrinkIntegral`. Lists are `listOf arbitrary` and shrink with `shrinkList shrink`.
8. `shrinkIntegral` is QuickCheck's: none for 0; for a negative `n`, `-n` first; then `0`, then `n - n/2`, `n - n/4`, … for every halving until it would reach `n` (with `quot`). So `shrinkIntegral 100 == [0,50,75,88,94,97,99]` and `shrinkIntegral (-100) == [100,0,-50,-75,-88,-94,-97,-99]`.
9. `shrinkList` is QuickCheck's: remove chunks of `n`, `n/2`, …, `1` consecutive elements (each chunk position in turn), then shrink one element at a time. `shrinkList shrinkIntegral [1,2,3,4]` is `[[],[3,4],[1,2],[2,3,4],[1,3,4],[1,2,4],[1,2,3],[0,2,3,4],[1,0,3,4],[1,1,3,4],[1,2,0,4],[1,2,2,4],[1,2,3,0],[1,2,3,2],[1,2,3,3]]`.
10. `checkWith args gen shr prop` runs test `i` (from 0) at size `i `mod` (maxSize + 1)`, threading one seed through every test from `mkSeed (seed args)`. At the first failing input `x` it shrinks greedily: replace `x` with the first candidate in `shr x` that also fails, at most `maxShrinks` times. The result is `Failed (i + 1) steps (show smallest)`, or `Passed numTests` if nothing fails. It's pure, so the same `Args` always give the same `Result`.
11. `quickCheck` runs `checkWith stdArgs arbitrary shrink` and prints `+++ OK, passed 100 tests.`, or `*** Failed after N tests and K shrinks:` followed by the counterexample on its own line.
12. `genExpr` uses `sized`: at size ≤ 1 a leaf (`IntE` in `[0, 1000]`, a `BoolE`, or a `Var` from a fixed list of names that aren't keywords); otherwise a mix of every constructor and every operator, with children at half the size. `shrinkExpr` offers the subterms first, then the same node with one child shrunk. Leaves shrink `IntE` toward 0 (staying non-negative), `BoolE True` to `BoolE False`, and a `Var` to `IntE 0`.

Example:

```
let x = 1 in let f = \y -> x + y in let x = 100 in f 1                ==>  2      (lexical scope)
let add = \x y -> x + y in let inc = add 1 in inc 41                   ==>  42     (currying)
let twice = \f x -> f (f x) in twice (\n -> n * 3) 2                   ==>  18
let rec fact n = if n < 1 then 1 else n * fact (n - 1) in fact 20      ==>  2432902008176640000
1 2                                                                    ==>  cannot call 1: it is not a function

ghci> checkWith stdArgs arbitrary shrink (\n -> n < (10 :: Integer))
Failed {afterTests = 15, shrinks = 1, counterexample = "10"}
ghci> checkWith stdArgs arbitrary shrink (\xs -> length (xs :: [Int]) < 3)
Failed {afterTests = 6, shrinks = 5, counterexample = "[0,0,0]"}
ghci> checkWith stdArgs { numTests = 300 } genExpr shrinkExpr prop_roundTrip
Passed 300
```

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| closures and scope | the lexical-scope example; closures in data; a closure returned from a closure | the body evaluated in the caller's environment (dynamic scope) |
| currying and application | partial application, `twice`, left-associative application, `f -1` | application parsed right to left, or `-` read as part of the argument |
| recursion | `let rec` factorial and Fibonacci; `def` in a program; `def` capturing a variable | the closure captures the environment *before* `f` is added |
| errors | `NotAFunction`, comparing functions, exact messages | `apply` falling through to an `error` call |
| closures terminate | `show`, `==` and `pretty` on a recursive closure finish | derived `Show`/`Eq` left on `Value` |
| printing and parsing functions | trees with `Lam`/`App`/`LetRec` print exactly as specified and parse back | the argument printed at level 7 |
| deterministic `Gen` | `sample` outputs above; same seed same values; `runGen` threads the seed | a fresh seed per draw, or the size used as the seed |
| combinators | ranges respected (including `chooseInteger` across a huge range), `frequency` weights over 4000 samples, `listOf` lengths ≤ size | an off-by-one in `mod`, or weights compared with `<` |
| shrinking functions | rules 8 and 9 exactly | candidates in a different order |
| runner and shrinking | the two `Failed` results above, exactly; a property that passes; `maxShrinks` respected | shrinking picks the *last* failing candidate, or counts tests from 0 |
| generator coverage | in 500 `genExpr` samples at size 30: every constructor and operator appears, no negative `IntE`, no keyword names, some depth > 3 | children generated at the same size (never stops) or always size 1 |
| shrinker sanity | every `shrinkExpr` candidate is smaller (by node count, then a leaf ranking) | a candidate as big as the original, so shrinking may never stop |
| round trip | `prop_roundTrip` passes 300 tests at three seeds; also the harness's own fixed corpus | printer and parser disagree on application or lambda levels |
| the canary | a printer that drops all parentheses is caught by *your* `checkWith` with *your* `genExpr`, and the counterexample is under 100 characters | the generator never nests a looser operator inside a tighter one, or shrinking doesn't run |
| the REPL | stage 5's binary test again, now with `def` and lambdas | |

Stages 1 to 5 run first. The canary exists so a property tester that never fails can't pass.

## Run it by hand

```
cabal repl
ghci> take 3 (sample 6 42 genExpr)
ghci> mapM_ (putStrLn . pretty) (take 5 (sample 8 1 genExpr))
ghci> quickCheck (\xs -> reverse (reverse xs) == (xs :: [Int]))
ghci> quickCheck (\xs -> reverse xs == (xs :: [Int]))
ghci> checkWith stdArgs genExpr shrinkExpr prop_roundTrip
cabal run mini
mini> def fib n = if n < 2 then n else fib (n - 1) + fib (n - 2)
mini> fib 15
610
```

## When it goes wrong

- **`show` or a check on closures never returns.** `Value` still derives `Show` or `Eq`, and a recursive closure contains itself. Write both instances by hand.
- **`<<loop>>` in `let rec`.** The new environment was built by evaluating something that needs it: for example, `eval env' (Lam …)` used to build `env'`. Construct the `VClosure` directly. A `Lam` needs no evaluation.
- **`genExpr` hangs or eats memory.** A recursive case doesn't shrink the size, so the tree never stops growing. Every child must use a smaller size, and size ≤ 1 must give a leaf.
- **The round trip fails on a generated tree.** Read the shrunk counterexample: it's usually one or two operators. Common causes are a keyword or `_`-starting name from the generator, a negative `IntE`, or an application or lambda level off by one in the printer.
- **Shrinking never ends or ends at a big example.** A candidate isn't smaller than its parent (a loop), or the subterms aren't offered first (a poor local minimum).
- **"Illegal deriving strategy: newtype".** You ran plain `ghc` or `runghc`, which default to GHC2021. The `newtype` strategy needs `DerivingStrategies`, which GHC2024 (the cabal file's language) includes. Add `-XGHC2024` or `{-# LANGUAGE DerivingStrategies #-}`. Either way, the wrapped type must already have the instances you derive.
- **Infinite recursion in the REPL** (`let rec f x = f x in f 1`) hangs and grows the heap, because fuel only counts statements. `Ctrl-C` exits; stretch goal 2 fixes it.

## Go deeper

- *Learn You a Haskell*: `higher-order-functions.md` ("Lambdas", "Why `foldr` works on infinite lists while `foldl` doesn't"), `functors-applicative-functors-and-monoids.md` ("On newtype laziness", "`type` vs. `newtype` vs. `data`"), `for-a-few-monads-more.md` ("Randomness and the state monad", the idea behind `Gen`). All under `~/learn/docs/haskell/lyah/source_md/`, via `learn docs haskell`.
- Base reference: `~/learn/docs/haskell/base-4.22.0.0-docs/Control-Monad-Fix.html` and `Data-Function.html` (`fix f = let x = f x in x`, knot-tying as a library function), `Data-List.html` (`iterate`, `cycle`, `unfoldr`), `Data-Word.html`.
- Real code, from `~/learn/projects/haskell/<name>` once fetched:
  - **dhall-haskell**: `dhall/src/Dhall/Eval.hs`. `data Closure a = Closure !Text !(Environment a) !(Expr Void a)` and `instantiate (Closure x env t) u = eval (Extend env x u) t` are your `VClosure` and `apply`, in a production evaluator.
  - **clash**: `clash-prelude/src/Clash/Signal/Internal.hs`. `data Signal (dom :: Domain) a = a :- Signal dom a`, its `Functor`/`Applicative` instances, and `simulate f = sample . f . fromList`: hardware as lazy infinite streams. Then `clash-prelude/src/Clash/Explicit/Mealy.hs` for `mealy`, a state machine as a function over streams.
  - **quickcheck**: `src/Test/QuickCheck/Gen.hs` has `newtype Gen a = MkGen { unGen :: QCGen -> Int -> a }`. It's a Reader over a *splittable* seed, not State; ask yourself why that lets it generate infinite structures lazily. `src/Test/QuickCheck/Arbitrary.hs` has `shrinkIntegral` and `shrinkList`, which should match yours line for line. `src/Test/QuickCheck/Property.hs` has `data Rose a` and `shrinking`: a lazy tree of shrinks, which is how multi-argument properties shrink every argument.
  - **shellcheck**: `src/ShellCheck/Parser.hs`. Search for `prop_` and `quickCheckAll`: hundreds of small properties next to the code they test.
- Stretch goals (unchecked):
  1. A `Testable` class, so `quickCheck` accepts `\x y -> …` of any arity: instances for `Bool` and for `(Arbitrary a, Show a, Testable p) => a -> p`. Shrinking every argument is where QuickCheck's rose tree comes in.
  2. Make runaway recursion recoverable: thread a step budget through `eval` (`StateT Int (Either EvalError)`, which changes its type), or wrap the shell's call in `System.Timeout.timeout` and force the result with `evaluate`.
  3. Two interpreters, one answer: a property that `runProgram` of `var r = e` leaves `r` equal to `eval` of `e`, for every generated closed `e`. It's a reference-model check, in Haskell.
