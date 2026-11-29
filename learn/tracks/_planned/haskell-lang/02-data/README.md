# Stage 2 · Data: a syntax tree, an evaluator and a pretty-printer

At the end of this stage Mini programs exist as values of an algebraic data type. `eval` computes
them or returns a precise error, and `pretty` prints them back with only the parentheses they need.

## Where this shows up for real

Every compiler, linter and formatter keeps the program as a tree. ShellCheck's `AST.hs`, Elm's
`AST/Source.hs` and Dhall's `Syntax/Expr.hs` are each a family of data types with one constructor
per kind of syntax, and every pass (checking, evaluating, printing, rewriting) is a function that
pattern-matches on them. In C the same tree is a struct with a `kind` enum and a union, and every
pass is a `switch` that silently does nothing when someone adds a new kind and forgets one case.
In Haskell the constructors *are* the kinds. With `-Wall`, GHC lists every function that doesn't
handle a new constructor, so adding syntax becomes a guided edit instead of a bug hunt.

Errors get the same treatment. `eval` returns `Either EvalError Value`: a caller can't use the
result without looking at which side it got. An unbound variable or a division by zero is an
ordinary value it can print, test or recover from. It isn't an exception or a sentinel that might
be ignored. The pretty-printer may look like a nicety, but formatters (fourmolu is one) and error
messages that quote code depend on it. In stage 6 it becomes a test oracle: print a random tree,
parse it back, and compare.

## What you'll learn

- **Algebraic data types:** sums (`|`, one of several shapes) of products (fields), the way to model anything with cases.
- **Pattern matching and structural recursion:** one equation per constructor, recursing into the children; the compiler checks you covered them all.
- **`Maybe` and `Either` for failure:** absence and errors are values, so the types say which functions can fail.
- **Records:** named fields, update syntax, and why fields in a sum type are a trap.
- **Type classes with default methods:** an interface where instances define whichever method is convenient (`MINIMAL`).
- **`deriving`:** `Eq`, `Show`, `Ord`, `Enum`, `Bounded` for free, including `[minBound .. maxBound]` to enumerate a type.
- **Precedence-aware printing:** pass the context's precedence down and add parentheses only when needed.

## Concepts, worked through

The snippets form one file, `Data.hs`; `runghc -XGHC2024 Data.hs` prints the output at the end.

**A sum of products.** A JSON value is *one of* six shapes, and some shapes carry data. Each
constructor is also a function: `JArr :: [Json] -> Json`. The type is recursive, because arrays
hold more `Json`:

```haskell
import Control.Exception (SomeException, displayException, evaluate, try)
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

**Structural recursion.** A function over a recursive type has one equation per constructor (or a
catch-all), and recursive calls on the children. It is the tree version of `foldr`. The `_` case
here covers the four leaf constructors at once:

```haskell
depth :: Json -> Int
depth (JArr xs) = 1 + maximum (0 : map depth xs)
depth (JObj kvs) = 1 + maximum (0 : map (depth . snd) kvs)
depth _ = 0
```

**Failure as a value.** `lookup` returns `Maybe`: there is a value or there isn't. When the caller
needs to know *why* something failed, give the error its own type and return `Either`. By
convention `Left` is the error, and `maybe`/`either` collapse the two cases:

```haskell
data PathError = NoSuchKey String | NotAnObject Json
  deriving (Eq, Show)

field :: String -> Json -> Either PathError Json
field k (JObj kvs) = maybe (Left (NoSuchKey k)) Right (lookup k kvs)
field _ other = Left (NotAnObject other)
```

**A class with a default method.** A type class is an interface: the methods any member type must
provide. A method can have a default written in terms of the others, which an instance may keep or
override. `Bool` overrides `renderAll`; `Json` keeps the default:

```haskell
class Render a where
  render :: a -> String
  renderAll :: [a] -> String
  renderAll xs = "[" ++ intercalate ", " (map render xs) ++ "]"

instance Render Json where
  render JNull = "null"
  render (JBool b) = if b then "true" else "false"
  render (JNum n) = show n
  render (JStr s) = show s
  render (JArr xs) = renderAll xs
  render (JObj kvs) = "{" ++ intercalate ", " [show k ++ ": " ++ render v | (k, v) <- kvs] ++ "}"

instance Render Bool where
  render b = if b then "yes" else "no"
  renderAll = unwords . map render
```

Your `Pretty` class has two methods, each defaulting to the other. `{-# MINIMAL pretty |
prettyPrec #-}` tells GHC an instance must define at least one, so it can warn about an instance
that would loop. `Show` works the same way with `show` and `showsPrec`.

**`deriving` and records.** `Enum` and `Bounded` let you list every constructor, which is handy
for tests over all operators. A record names its fields: each field is also an accessor function,
and `p { width = 16 }` builds a *new* value with one field changed (nothing is mutated). The trap is
a record field in a sum type: `radius` exists for both constructors, but only `Circle` has one.
GHC 9.14's `-Wall` warns at compile time (`-Wincomplete-record-selectors`), and at run time it
crashes:

```haskell
data Dir = In | Out | InOut
  deriving (Show, Eq, Ord, Enum, Bounded)

data Port = Port { portName :: String, width :: Int, dir :: Dir }
  deriving (Show, Eq)

data Shape = Circle { radius :: Double } | Square { side :: Double }
  deriving (Show)
```

**Printing with precedence.** Function types associate to the right: `Int -> Int -> Bool` means
`Int -> (Int -> Bool)`. A printer that adds parentheses only where needed passes down "how tightly
does my context bind?" The left side of an arrow is printed at a higher level, so an arrow there
gets parentheses; the right side is printed at the arrow's own level, so a chain stays flat. Your
`prettyPrec` does exactly this for Mini's operators, with left-associative ones mirrored:

```haskell
data Ty = TInt | TBool | TFun Ty Ty

showTy :: Int -> Ty -> String
showTy _ TInt = "Int"
showTy _ TBool = "Bool"
showTy p (TFun a b) = parens (p > 0) (showTy 1 a ++ " -> " ++ showTy 0 b)
  where
    parens True s = "(" ++ s ++ ")"
    parens False s = s

main :: IO ()
main = do
  let doc = JObj [("name", JStr "uart"), ("regs", JArr [JNum 0, JObj [("rw", JBool True)]])]
  print (depth doc)
  print (field "name" doc, field "irq" doc, field "x" (JNum 3))
  putStrLn (render doc)
  putStrLn (renderAll [True, False])
  let p = Port { portName = "data", width = 8, dir = In }
  print (p { width = 16 }, width p, [minBound .. maxBound :: Dir])
  r <- try (evaluate (radius (Square 2)))
  putStrLn (either (\e -> "crash: " ++ takeWhile (/= '\n') (displayException (e :: SomeException))) show r)
  putStrLn (showTy 0 (TFun TInt (TFun TInt TBool)))
  putStrLn (showTy 0 (TFun (TFun TInt TInt) TBool))
```

```
3
(Right (JStr "uart"),Left (NoSuchKey "irq"),Left (NotAnObject (JNum 3)))
{"name": "uart", "regs": [0, {"rw": true}]}
yes no
(Port {portName = "data", width = 16, dir = In},8,[In,Out,InOut])
crash: No match in record selector radius
Int -> Int -> Bool
(Int -> Int) -> Bool
```

| idea | write | get |
|---|---|---|
| a type with cases | `data T = A Int \| B T T` | constructors as functions; exhaustiveness warnings |
| failure with a reason | `Either Err a`, `Left e` / `Right x` | errors as values the caller must open |
| shared interface | `class C a where m :: a -> String` plus `instance C T` | `m` works on every member type |
| free instances | `deriving (Eq, Show, Enum, Bounded)` | `==`, `show`, `[minBound .. maxBound]` |
| minimal parentheses | pass the context's level down; parenthesize if yours is lower | output that parses back to the same tree |

## Your task

Write **`src/Mini/Syntax.hs`** (the starter holds only the module header; type the declarations
below), **`src/Mini/Eval.hs`** and **`src/Mini/Pretty.hs`** (starters with `undefined` bodies).
Don't edit `src/Mini/Token.hs`, `mini.cabal` or `tests/`.

```haskell
module Mini.Syntax (UnOp (..), BinOp (..), Expr (..), Value (..), Type (..), typeOf, EvalError (..), Env) where

import Data.Map.Strict (Map)

data UnOp = Neg | Not
  deriving (Eq, Show, Enum, Bounded)

data BinOp = Add | Sub | Mul | Div | Mod | Eq | Ne | Lt | Le | Gt | Ge | And | Or
  deriving (Eq, Show, Enum, Bounded)

data Expr
  = IntE Integer | BoolE Bool | Var String
  | Unary UnOp Expr
  | Binary BinOp Expr Expr
  | If Expr Expr Expr              -- if c then t else e
  | Let String Expr Expr           -- let x = e in body
  deriving (Eq, Show)

data Value = VInt Integer | VBool Bool
  deriving (Eq, Show)

data Type = IntType | BoolType
  deriving (Eq, Show)

typeOf :: Value -> Type

data EvalError
  = UnboundVariable String
  | TypeMismatch { expectedType :: Type, actualValue :: Value }
  | DivideByZero
  deriving (Eq, Show)

type Env = Map String Value

-- Mini/Eval.hs
eval :: Env -> Expr -> Either EvalError Value

-- Mini/Pretty.hs
class Pretty a where
  pretty :: a -> String
  pretty = prettyPrec 0
  prettyPrec :: Int -> a -> String
  prettyPrec _ = pretty
  {-# MINIMAL pretty | prettyPrec #-}

opSymbol :: BinOp -> String   -- "+" "-" "*" "/" "%" "==" "!=" "<" "<=" ">" ">=" "&&" "||"
opLevel  :: BinOp -> Int      -- || 1, && 2, comparisons 3, + - 4, * / % 5
instance Pretty Expr; instance Pretty Value; instance Pretty Type; instance Pretty EvalError
```

Evaluation rules:

1. Literals evaluate to themselves. `Var x` looks `x` up in the environment, or fails with `UnboundVariable x`.
2. `Neg` needs an int and `Not` a bool. Any operand of the wrong type fails with `TypeMismatch t v`, where `t` is the type that was needed and `v` the value that arrived.
3. `+ - *` work on ints of any size. `/` truncates toward zero (`quot`) and `%` takes the sign of the dividend (`rem`), as in C and SystemVerilog: `-7 / 2 == -3`, `-7 % 2 == -1`. A zero divisor fails with `DivideByZero`.
4. `< <= > >=` compare ints. `==` and `!=` compare two ints or two bools; the right operand must have the left one's type (`1 == true` fails with `TypeMismatch IntType (VBool True)`).
5. `&&` and `||` short-circuit: the left side must be a bool, and the right side is evaluated only when it decides the result. `false && 1 / 0 == 1` is `false`, while `true && 1` fails with `TypeMismatch BoolType (VInt 1)`.
6. Other binary operators evaluate the left operand, then the right; the first error wins (`z + 1 / 0` with `z` unbound fails with `UnboundVariable "z"`).
7. `If` needs a bool condition and evaluates only the chosen branch (`if true then 1 else 1 / 0` is `1`).
8. `Let x e body` evaluates `e` in the current environment, then `body` with `x` bound, shadowing any outer `x`.

Printing rules (`pretty = prettyPrec 0`; `prettyPrec p e` adds parentheses around `e` when `e`'s level is lower than `p`):

9. Levels: `Let` and `If` 0, then `opLevel` for binary operators, `Unary` 6, literals and variables never need parentheses.
10. A binary operator at level `l` prints its left operand at `l` and its right at `l + 1`, because all of them associate to the left. Comparisons are non-associative: both sides print at 4. Always `a op b`, with single spaces.
11. `Unary Neg e` is `"-"` then `e` at level 6; `Unary Not e` is `"not "` then `e` at 6. `If` and `Let` print their parts at level 0: `if c then t else e`, `let x = e in body`.
12. `pretty` on values gives `42`, `-3`, `true`, `false`; on types `int`, `bool`; on errors exactly `unbound variable 'x'`, `type error: expected int, got true` and `division by zero`.

Example (with `y = 7` in the environment):

```
pretty                                         eval
(1 + 2) * 3                                    VInt 9
10 - (4 - 3)                                   VInt 9
let x = 5 in x + (if x < 3 then 1 else 2)      VInt 7
false && 1 / 0 == 1                            VBool False
(1 < 2) < true                                 TypeMismatch {expectedType = IntType, actualValue = VBool True}
--y                                            VInt 7
let y = 1 in let y = y + 10 in y               VInt 11
```

`--y` looks odd but is right: Mini comments start with `#`, so the lexer reads two minus signs.

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| typeOf, deriving | `typeOf`; 13 operators in `[minBound .. maxBound]`; `opSymbol` gives 13 different strings | a constructor missing or in another order |
| arithmetic | `+ - * / %` including negatives, `quot`/`rem` signs and big integers | `div`/`mod` used (they round toward minus infinity) |
| comparisons and equality | every comparison; `==`/`!=` on ints and on bools; mixed types | equality not checking the right operand's type |
| short-circuit and laziness | `&&`/`\|\|` skip the right side; `if` skips the other branch | both operands evaluated up front |
| errors | the exact `EvalError` values above, including which error wins when two are possible | evaluating the right operand before the left |
| let and shadowing | nested lets, shadowing, a let in an operand | the body evaluated in the outer environment |
| printing precedence | a table of trees and their exact strings: associativity both ways, comparisons, unary, `if`/`let` as operands | right operand printed at the same level, or `if` not parenthesized inside an operator |
| printing values, types and errors | exact strings | `show` used where `pretty` was meant |
| Pretty defaults | an instance defining only `pretty`, and one defining only `prettyPrec`, both work | a default method missing |

Stage 1's checks run first and must keep passing.

## Run it by hand

```
cabal repl
ghci> import qualified Data.Map.Strict as Map
ghci> let e = Binary Mul (Binary Add (IntE 1) (IntE 2)) (IntE 3)
ghci> putStrLn (pretty e)
ghci> eval Map.empty e
ghci> eval (Map.fromList [("x", VInt 2)]) (Binary Div (Var "x") (IntE 0))
cabal test --test-show-details=direct        # all stages so far
```

You can't type Mini source yet; the parser comes next. Build trees by hand in ghci or in
`-- >>>` lenses (`<leader>cl` runs them).

## When it goes wrong

- **"Pattern match(es) are non-exhaustive"** (a warning in `-Wall`; `]d` jumps to it). The message lists the constructors you missed. In `eval` that usually means a new operator you haven't handled.
- **"No match in record selector expectedType" at run time.** You called a field accessor on the wrong constructor. Pattern match on `TypeMismatch t v` instead.
- **A printing check shows `1 - 2 - 3` where `1 - (2 - 3)` was expected, or the reverse.** The left and right levels are swapped. Write out which side of a left-associative operator may hold the same operator without parentheses.
- **The pretty-printer loops forever.** An instance defines neither `pretty` nor `prettyPrec`, so the two defaults call each other. The `MINIMAL` pragma makes GHC warn about this; read the warning.
- **A type error that mentions `Map k a`.** `Data.Map` takes the key first and the map last: `Map.lookup x env`, `Map.insert x v env`. `K` on `Map.lookup` shows `Ord k => k -> Map k a -> Maybe a`, and `grd` jumps to where you imported it. (Mini's constructor `Eq` and the Prelude's class `Eq` don't clash: constructors and classes live in different namespaces.)

## Go deeper

- *Learn You a Haskell*, `~/learn/docs/haskell/lyah/source_md/making-our-own-types-and-typeclasses.md`: "Algebraic data types intro", "Record syntax", "Derived instances", "Recursive data structures", "Typeclasses 102". Also `syntax-in-functions.md` for "Case expressions". `learn docs haskell` / `<leader>lD`.
- Base reference: `~/learn/docs/haskell/base-4.22.0.0-docs/Data-Either.html` (`either`, `lefts`, `partitionEithers`), `Data-Maybe.html`, and `Prelude.html#t:Show` for `showsPrec` and `showParen`, the standard library's version of rule 10. `ghci> :doc showParen`.
- Real syntax trees, from `~/learn/projects/haskell/<name>` once fetched:
  - **shellcheck**: `src/ShellCheck/AST.hs`. `data Token = OuterToken Id (InnerToken Token)` wraps every node with an id that warnings point back to, the same job your `Located` will do for statements. Count the constructors of `InnerToken`: that's all of shell syntax.
  - **elm-compiler**: `compiler/src/AST/Source.hs`, the tree straight out of Elm's parser, with positions on every node.
  - **dhall-haskell**: `dhall/src/Dhall/Syntax/Expr.hs`, one big `Expr` type for a whole configuration language, and `dhall/src/Dhall/Pretty/Internal.hs`, its precedence-aware printer.
  - **bsc**: `src/comp/CSyntax.hs`, the syntax tree of the Bluespec hardware language.
- Stretch goals (unchecked):
  1. Write `prettyPrec` with `ShowS` (`String -> String`) and `showParen`, as `showsPrec` does, so that long outputs don't re-copy strings with `++`. Time both on a deep tree.
  2. Add a constant-folding pass, `fold :: Expr -> Expr`, that replaces `Binary Add (IntE 2) (IntE 3)` with `IntE 5` and leaves anything with a variable alone. Check by hand that `eval` gives the same result before and after.
  3. Make `eval` collect *all* type errors in an `if` (both branches) instead of the first. What type would it return, and why is that a different shape of computation?
