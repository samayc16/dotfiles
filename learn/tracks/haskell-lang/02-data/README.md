# Stage 2 · Data: AST, eval, printer

At the end of this stage Mini programs exist as values of an algebraic data type. `eval` computes them or returns a precise error, and `pretty` prints them back with only the parentheses they need.

## Where this shows up for real

Every compiler, linter and formatter keeps the program as a tree. ShellCheck, Elm and Dhall each define a family of data types with one constructor per kind of syntax. Every pass (checking, evaluating, printing, rewriting) is a function that pattern-matches on them.

In C the same tree is a struct with a `kind` enum and a union, and every pass is a `switch`. When someone adds a new kind and forgets a case, the `switch` silently does nothing.

In Haskell the constructors *are* the kinds. With `-Wall`, GHC lists every function that doesn't handle a new constructor. Adding syntax becomes a guided edit instead of a bug hunt.

Errors get the same treatment. `eval` returns `Either EvalError Value`, and a caller can't use the result without looking at which side it got. An unbound variable or a division by zero is an ordinary value to print, test or recover from, not an exception or a sentinel that might be ignored.

The pretty-printer may look like a nicety, but formatters (fourmolu is one) depend on it, and so do error messages that quote code. In stage 6 it becomes a test oracle: print a random tree, parse it back, and compare.

## What you'll learn

- **Algebraic data types**: sums (one of several shapes) of products (fields). They model anything with cases.
- **Pattern matching and structural recursion**: one equation per constructor, recursing into the children. The compiler checks you covered them all.
- **`Maybe` and `Either` for failure**: absence and errors are values, so the types say which functions can fail.
- **Records**: named fields and update syntax, and why fields in a sum type are a trap.
- **Type classes with default methods**: an interface where each instance defines whichever method is convenient (`MINIMAL`).
- **`deriving`**: `Eq`, `Show`, `Ord`, `Enum`, `Bounded` for free, including `[minBound .. maxBound]` to list every value.
- **Precedence-aware printing**: pass the context's precedence down, and add parentheses only when needed.

## Concepts, worked through

The snippets form one file, `Data.hs`, and its output is at the end. Run it with:

```
runghc -XGHC2024 Data.hs
```

### A sum of products

A JSON value is *one of* six shapes, and some shapes carry data. Each constructor is also a function: `JArr :: [Json] -> Json`. The type is recursive, because arrays hold more `Json`.

```haskell
import Control.Exception
  (SomeException, displayException, evaluate, try)
import Data.List (intercalate)

data Json
  = JNull
  | JBool Bool
  | JNum Integer
  | JStr String
  | JArr [Json]
  | JObj [(String, Json)]
  deriving (Eq, Show)
```

### Structural recursion

A function over a recursive type has one equation per constructor (or a catch-all), and calls itself on the children. It's the tree version of `foldr`. The `_` case covers the four leaf constructors at once.

```haskell
depth :: Json -> Int
depth (JArr xs) = 1 + maximum (0 : map depth xs)
depth (JObj kvs) = 1 + maximum (0 : map (depth . snd) kvs)
depth _ = 0
```

### Failure as a value

`lookup` returns `Maybe`: there's a value or there isn't. When the caller needs to know *why* something failed, give the error its own type and return `Either`. By convention `Left` is the error. `maybe` and `either` collapse the two cases.

```haskell
data PathError = NoSuchKey String | NotAnObject Json
  deriving (Eq, Show)

field :: String -> Json -> Either PathError Json
field k (JObj kvs) =
  maybe (Left (NoSuchKey k)) Right (lookup k kvs)
field _ other = Left (NotAnObject other)
```

### A class with a default method

A type class is an interface: the methods any member type must provide. A method can have a default written in terms of the others, which an instance may keep or override. `Bool` overrides `renderAll`; `Json` keeps the default.

```haskell
class Render a where
  render :: a -> String
  renderAll :: [a] -> String
  renderAll xs =
    "[" ++ intercalate ", " (map render xs) ++ "]"

instance Render Json where
  render JNull = "null"
  render (JBool b) = if b then "true" else "false"
  render (JNum n) = show n
  render (JStr s) = show s
  render (JArr xs) = renderAll xs
  render (JObj kvs) =
    "{" ++ intercalate ", " (map pair kvs) ++ "}"
    where
      pair (k, v) = show k ++ ": " ++ render v

instance Render Bool where
  render b = if b then "yes" else "no"
  renderAll = unwords . map render
```

Your `Pretty` class has two methods, each defaulting to the other. `{-# MINIMAL pretty | prettyPrec #-}` tells GHC an instance must define at least one, so it can warn about an instance that would loop. `Show` works the same way, with `show` and `showsPrec`.

### deriving and records

`Enum` and `Bounded` let you list every constructor, which is handy for tests that cover every operator.

A record names its fields. Each field is also an accessor function, and `p {width = 16}` builds a *new* value with one field changed. Nothing is mutated.

The trap is a record field in a sum type. `radius` exists for both constructors, but only `Circle` has one. GHC 9.14's `-Wall` warns at compile time (`-Wincomplete-record-selectors`), and at run time it crashes.

```haskell
data Dir = In | Out | InOut
  deriving (Show, Eq, Ord, Enum, Bounded)

data Port = Port
  { portName :: String, width :: Int, dir :: Dir }
  deriving (Show, Eq)

data Shape
  = Circle { radius :: Double }
  | Square { side :: Double }
  deriving (Show)
```

### Printing with precedence

Function types associate to the right: `Int -> Int -> Bool` means `Int -> (Int -> Bool)`. A printer that adds parentheses only where needed passes down "how tightly does my context bind?"

The left side of an arrow is printed at a higher level, so an arrow there gets parentheses. The right side is printed at the arrow's own level, so a chain stays flat. Your `prettyPrec` does exactly this for Mini's operators, mirrored because they associate to the left.

```haskell
data Ty = TInt | TBool | TFun Ty Ty

showTy :: Int -> Ty -> String
showTy _ TInt = "Int"
showTy _ TBool = "Bool"
showTy p (TFun a b) =
  parens (p > 0) (showTy 1 a ++ " -> " ++ showTy 0 b)
  where
    parens True s = "(" ++ s ++ ")"
    parens False s = s

main :: IO ()
main = do
  let regs = JArr [JNum 0, JObj [("rw", JBool True)]]
      doc = JObj [("name", JStr "uart"), ("regs", regs)]
  print (depth doc)
  print (field "name" doc)
  print (field "irq" doc)
  print (field "x" (JNum 3))
  putStrLn (render doc)
  putStrLn (renderAll [True, False])
  let p = Port {portName = "d", width = 8, dir = In}
  print (p {width = 16})
  print (width p, [minBound .. maxBound :: Dir])
  r <- try (evaluate (radius (Square 2)))
  putStrLn (either crash show r)
  putStrLn (showTy 0 (TFun TInt (TFun TInt TBool)))
  putStrLn (showTy 0 (TFun (TFun TInt TInt) TBool))
  where
    crash :: SomeException -> String
    crash e = "crash: " ++ firstLine (displayException e)
    firstLine = takeWhile (/= '\n')
```

Output:

```
3
Right (JStr "uart")
Left (NoSuchKey "irq")
Left (NotAnObject (JNum 3))
{"name": "uart", "regs": [0, {"rw": true}]}
yes no
Port {portName = "d", width = 16, dir = In}
(8,[In,Out,InOut])
crash: No match in record selector radius
Int -> Int -> Bool
(Int -> Int) -> Bool
```

### Summary

- **A type with cases**: `data T = A Int | B T T`. You get constructors as functions, and warnings for missing cases.
- **Failure with a reason**: `Either Err a`, built with `Left e` or `Right x`. The caller has to open it.
- **A shared interface**: `class C a where …` plus one `instance` per type.
- **Free instances**: `deriving (Eq, Show, Enum, Bounded)` gives `==`, `show` and `[minBound .. maxBound]`.
- **Minimal parentheses**: pass the context's level down, and parenthesize when yours is lower.

## Your task

Write these three files:

- **`src/Mini/Syntax.hs`**: the starter holds only the module header. Type in the declarations below.
- **`src/Mini/Eval.hs`** and **`src/Mini/Pretty.hs`**: starters with `undefined` bodies.

Don't edit `src/Mini/Token.hs`, `mini.cabal` or `tests/`.

```haskell
module Mini.Syntax
  ( UnOp (..), BinOp (..), Expr (..), Value (..)
  , Type (..), typeOf, EvalError (..), Env
  ) where

import Data.Map.Strict (Map)

data UnOp = Neg | Not
  deriving (Eq, Show, Enum, Bounded)

data BinOp
  = Add | Sub | Mul | Div | Mod
  | Eq | Ne | Lt | Le | Gt | Ge
  | And | Or
  deriving (Eq, Show, Enum, Bounded)

data Expr
  = IntE Integer
  | BoolE Bool
  | Var String
  | Unary UnOp Expr
  | Binary BinOp Expr Expr
  | If Expr Expr Expr     -- if c then t else e
  | Let String Expr Expr  -- let x = e in body
  deriving (Eq, Show)

data Value = VInt Integer | VBool Bool
  deriving (Eq, Show)

data Type = IntType | BoolType
  deriving (Eq, Show)

typeOf :: Value -> Type

data EvalError
  = UnboundVariable String
  | TypeMismatch
      { expectedType :: Type, actualValue :: Value }
  | DivideByZero
  deriving (Eq, Show)

type Env = Map String Value
```

```haskell
-- Mini/Eval.hs
eval :: Env -> Expr -> Either EvalError Value
```

```haskell
-- Mini/Pretty.hs
class Pretty a where
  pretty :: a -> String
  pretty = prettyPrec 0
  prettyPrec :: Int -> a -> String
  prettyPrec _ = pretty
  {-# MINIMAL pretty | prettyPrec #-}

-- "+" "-" "*" "/" "%" "==" "!=" "<" "<="
-- ">" ">=" "&&" "||"
opSymbol :: BinOp -> String

-- || 1, && 2, comparisons 3, + - 4, * / % 5
opLevel :: BinOp -> Int

instance Pretty Expr
instance Pretty Value
instance Pretty Type
instance Pretty EvalError
```

Evaluation rules:

1. Literals evaluate to themselves. `Var x` looks `x` up in the environment, or fails with `UnboundVariable x`.
2. `Neg` needs an int and `Not` a bool. An operand of the wrong type fails with `TypeMismatch t v`: `t` is the type that was needed, `v` the value that arrived.
3. `+ - *` work on ints of any size. `/` truncates toward zero (`quot`) and `%` takes the sign of the dividend (`rem`), as in C and SystemVerilog: `-7 / 2` is `-3`, and `-7 % 2` is `-1`. A zero divisor fails with `DivideByZero`.
4. `< <= > >=` compare ints. `==` and `!=` compare two ints or two bools. The right operand must have the left one's type: `1 == true` fails with `TypeMismatch IntType (VBool True)`.
5. `&&` and `||` short-circuit. The left side must be a bool, and the right side is evaluated only when it decides the result. So `false && 1 / 0 == 1` is `false`, while `true && 1` fails with `TypeMismatch BoolType (VInt 1)`.
6. Other binary operators evaluate the left operand, then the right, and the first error wins. With `z` unbound, `z + 1 / 0` fails with `UnboundVariable "z"`.
7. `If` needs a bool condition and evaluates only the chosen branch: `if true then 1 else 1 / 0` is `1`.
8. `Let x e body` evaluates `e` in the current environment, then `body` with `x` bound, shadowing any outer `x`.

Printing rules. `pretty` is `prettyPrec 0`, and `prettyPrec p e` wraps `e` in parentheses when `e`'s level is lower than `p`:

9. Levels: `Let` and `If` are 0, binary operators use `opLevel`, `Unary` is 6, and literals and variables never need parentheses.
10. A binary operator at level `l` prints its left operand at `l` and its right at `l + 1`, because they all associate to the left. Comparisons are non-associative, so both sides print at 4. The format is always `a op b` with single spaces.
11. `Unary Neg e` is `"-"` then `e` at level 6, and `Unary Not e` is `"not "` then `e` at 6. `If` and `Let` print their parts at level 0: `if c then t else e` and `let x = e in body`.
12. On values, `pretty` gives `42`, `-3`, `true` and `false`. On types it gives `int` and `bool`. On errors it gives exactly `unbound variable 'x'`, `type error: expected int, got true` and `division by zero`.

Examples, with `y = 7` in the environment. Each shows what `pretty` prints, then what `eval` returns:

```
(1 + 2) * 3
  Right (VInt 9)
10 - (4 - 3)
  Right (VInt 9)
let x = 5 in x + (if x < 3 then 1 else 2)
  Right (VInt 7)
false && 1 / 0 == 1
  Right (VBool False)
(1 < 2) < true
  Left (TypeMismatch IntType (VBool True))
--y
  Right (VInt 7)
let y = 1 in let y = y + 10 in y
  Right (VInt 11)
```

`--y` looks odd but is right. Mini comments start with `#`, so the lexer reads two minus signs.

## What the checks test

- **typeOf and deriving**: `typeOf`; 13 operators in `[minBound .. maxBound]`; `opSymbol` gives 13 different strings; `opLevel` for every operator. A failure usually means a constructor is missing or in another order.
- **arithmetic**: `+ - * / %` including negatives, the signs of `quot`/`rem`, and big integers. A failure usually means `div`/`mod`, which round toward minus infinity.
- **comparisons and equality**: every comparison; `==`/`!=` on ints and on bools; mixed types. A failure usually means equality doesn't check the right operand's type.
- **short-circuit and laziness**: `&&`/`||` skip the right side; `if` skips the other branch. A failure usually means both operands are evaluated up front.
- **errors**: the exact `EvalError` values above, including which error wins when two are possible. A failure usually means the right operand is evaluated before the left.
- **let and shadowing**: nested lets, shadowing, a let inside an operand. A failure usually means the body is evaluated in the outer environment.
- **printing precedence**: a table of trees and their exact strings, covering associativity both ways, comparisons, unary operators, and `if`/`let` as operands. A failure usually means the right operand is printed at the same level, or an `if` inside an operator isn't parenthesized.
- **printing values, types and errors**: exact strings. A failure usually means `show` was used where `pretty` was meant.
- **Pretty defaults**: an instance defining only `pretty`, and one defining only `prettyPrec`, both work. A failure usually means a default method is missing.

Stage 1's checks run first and must keep passing.

Until `Syntax.hs` has its declarations, stage 2 reports one line, `✗ tests/Stage02.hs builds`, followed by GHC's list of the names it can't find. That list is your to-do list.

## Run it by hand

```
cabal repl
```

```
ghci> import qualified Data.Map.Strict as Map
ghci> let one = IntE 1
ghci> let e = Binary Mul (Binary Add one one) one
ghci> putStrLn (pretty e)
ghci> eval Map.empty e
ghci> let env = Map.fromList [("x", VInt 2)]
ghci> eval env (Binary Div (Var "x") (IntE 0))
```

All checks so far:

```
cabal test --test-show-details=direct
```

You can't type Mini source yet; the parser comes next. Build trees by hand in ghci, or in `-- >>>` lenses that `<leader>cl` runs.

## When it goes wrong

- **"Pattern match(es) are non-exhaustive"**: a `-Wall` warning; `]d` jumps to it. The message lists the constructors you missed. In `eval` that usually means a new operator you haven't handled.
- **"No match in record selector expectedType" at run time**: you called a field accessor on the wrong constructor. Pattern match on `TypeMismatch t v` instead.
- **`1 - 2 - 3` where `1 - (2 - 3)` was expected, or the reverse**: the left and right levels are swapped. Work out which side of a left-associative operator may hold the same operator without parentheses.
- **The pretty-printer loops forever**: an instance defines neither `pretty` nor `prettyPrec`, so the two defaults call each other. The `MINIMAL` pragma makes GHC warn about this; read the warning.
- **A type error that mentions `Map k a`**: `Data.Map` takes the key first and the map last, as in `Map.lookup x env` and `Map.insert x v env`. `K` on `Map.lookup` shows its type, and `grd` jumps to where you imported it. Mini's constructor `Eq` and the Prelude's class `Eq` don't clash, because constructors and classes live in different namespaces.

## Go deeper

*Learn You a Haskell*: read "Algebraic data types intro", "Record syntax", "Derived instances", "Recursive data structures" and "Typeclasses 102". `syntax-in-functions.md` has "Case expressions". Open them with `learn docs haskell` or `<leader>lD`.

```
~/learn/docs/haskell/lyah/source_md/
  making-our-own-types-and-typeclasses.md
  syntax-in-functions.md
```

The base reference: `either`, `lefts`, `partitionEithers`, and `Show`'s `showsPrec` and `showParen`, the standard library's version of rule 10. `ghci> :doc showParen` works offline.

```
~/learn/docs/haskell/base-4.22.0.0-docs/
  Data-Either.html
  Data-Maybe.html
  Prelude.html#t:Show
```

Real syntax trees to read. Once fetched, each repository lives under:

```
~/learn/projects/haskell/<name>/
```

- **shellcheck**: every node is wrapped with an id that warnings point back to, the job your `Located` will do for statements. Count the constructors of `InnerToken`: that's all of shell syntax.

  ```haskell
  data Token = OuterToken Id (InnerToken Token)
  ```

  ```
  src/ShellCheck/AST.hs
  ```

- **elm-compiler**: the tree straight out of Elm's parser, with positions on every node.

  ```
  compiler/src/AST/Source.hs
  ```

- **dhall-haskell**: one big `Expr` type for a whole configuration language, and its precedence-aware printer.

  ```
  dhall/src/Dhall/Syntax/Expr.hs
  dhall/src/Dhall/Pretty/Internal.hs
  ```

- **bsc**: the syntax tree of the Bluespec hardware language.

  ```
  src/comp/CSyntax.hs
  ```

Stretch goals (unchecked):

1. Write `prettyPrec` with `ShowS` (`String -> String`) and `showParen`, as `showsPrec` does, so long outputs don't re-copy strings with `++`. Time both on a deep tree.
2. Add a constant-folding pass, `fold :: Expr -> Expr`, that turns `Binary Add (IntE 2) (IntE 3)` into `IntE 5` and leaves anything with a variable alone. Check by hand that `eval` gives the same result before and after.
3. Make `eval` collect *all* the type errors in an `if` (both branches) instead of the first. What type would it return, and why is that a different shape of computation?
