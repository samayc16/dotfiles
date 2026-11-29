# Stage 3 · Parsing with Applicative

At the end of this stage `parseExpr "let x = 2 in x * (3 + 4)"` returns the syntax tree from stage 2. A mistake comes back as `1:5: expected expression, found '*'`, pointing at the token that broke it.

## Where this shows up for real

There are two ways to get a parser. One is to write a grammar file and generate the parser: GHC does that with Happy, and PureScript too. The other is to write the parser as ordinary code, built from small parsers combined by functions. ShellCheck, Pandoc and Dhall do that with Parsec-style libraries, and Elm with a parser type of its own.

The second way needs no generator step and no separate grammar language. The grammar is a set of Haskell definitions that read like BNF, and it can use every abstraction the language has. A parser for "a comma-separated list of X" is just a function that takes the parser for X.

That works because a parser is a *value* of type `Parser a`: something that consumes tokens and produces an `a`. It's a `Functor`, an `Applicative` and an `Alternative`, the same classes `Maybe` and lists belong to. Once you write those three instances, the standard library's `many`, `some`, `optional` and `traverse` work on your parser for free.

The hard part in practice is errors. A parser that only says "no" is useless on a 300-line file. So your `Parser` keeps track of the furthest point it reached and what it would have accepted there. Every serious combinator library has had to solve this.

## What you'll learn

- **Functor**: `fmap` changes what a parser returns without changing what it consumes.
- **Applicative**: run independent parsers in sequence and combine their results. Currying is why `f <$> p <*> q <*> r` works for any number of arguments.
- **`<$`, `<*`, `*>`**: sequence everything but keep only the results you care about, so punctuation disappears from the code.
- **Alternative**: choice (`<|>`) and failure (`empty`), which give you `many`, `some` and `optional`.
- **Semigroup**: an associative way to combine two errors, so errors from different branches merge cleanly.
- **Precedence climbing with `chainl1`**: one grammar rule per precedence level, with left associativity from a `foldl`.
- **Labels (`<?>`)**: turn "expected '(' or integer or identifier or …" into "expected expression".

## Concepts, worked through

The snippets form `Applicative.hs`, and its output is at the end. Run it with:

```
runghc -XGHC2024 Applicative.hs
```

### Functor keeps the shape

`fmap f` applied to `Just 2` gives `Just 3`. Applied to `Left "no"` it gives `Left "no"` unchanged, and applied to a list it maps every element. Functions are functors too: `fmap (* 2) (+ 10)` is composition.

For a parser, `fmap f p` consumes exactly what `p` consumes and returns `f` of its result.

```haskell
import Control.Applicative (Alternative (..))
import Data.Char (isDigit)

shapes :: IO ()
shapes = do
  print (fmap (+ 1) (Just 2 :: Maybe Int))
  print (fmap (+ 1) (Left "no" :: Either String Int))
  print (fmap (+ 1) [1, 2, 3 :: Int])
  print (fmap (* 2) (+ 10) (1 :: Int))
```

### Applicative: apply a boxed function

`fmap` can't handle a two-argument function over two boxed values. `Port <$> name n` gives `Maybe (Int -> Port)`, a function inside a `Maybe`, and `<*>` applies it to the next boxed argument. Any `Nothing` along the way makes the whole result `Nothing`.

This is currying at work. A constructor with *k* fields takes one argument at a time, so `<$>` followed by *k − 1* `<*>`s works for any *k*.

```haskell
data Port = Port String Int deriving (Show)

name :: String -> Maybe String
name s = if null s then Nothing else Just s

width :: Int -> Maybe Int
width w = if w > 0 && w <= 64 then Just w else Nothing
```

### A parser from scratch

Here is a character-level parser that fails with `Nothing`. It's the same idea as your token-level `Parser`, with simpler errors.

Note what `<*>` does with the input: it runs the function parser, then runs the argument parser *on what's left*. That threading of the rest of the input is the whole trick. `<|>` tries the second parser on the *original* input when the first one fails.

```haskell
newtype P a = P {runP :: String -> Maybe (a, String)}

instance Functor P where
  fmap f (P p) = P $ \s -> case p s of
    Nothing -> Nothing
    Just (a, rest) -> Just (f a, rest)

instance Applicative P where
  pure a = P $ \s -> Just (a, s)
  P pf <*> P pa = P $ \s -> case pf s of
    Nothing -> Nothing
    Just (f, rest) -> case pa rest of
      Nothing -> Nothing
      Just (a, rest') -> Just (f a, rest')

instance Alternative P where
  empty = P (const Nothing)
  P p <|> P q = P $ \s -> maybe (q s) Just (p s)

char :: Char -> P Char
char c = P $ \s -> case s of
  (x : xs) | x == c -> Just (c, xs)
  _ -> Nothing

number :: P Int
number = read <$> some digit
  where
    digit = P $ \s -> case s of
      (x : xs) | isDigit x -> Just (x, xs)
      _ -> Nothing
```

`some digit` (one or more) and its partner `many` (zero or more) come from `Alternative` for free:

```haskell
many v = some v <|> pure []
some v = (:) <$> v <*> many v
```

One gotcha: if `v` can succeed without consuming anything, `many v` never stops.

### Keeping only the results you want

`p <* q` runs both and keeps `p`'s result. `p *> q` keeps `q`'s. `x <$ p` runs `p` and returns `x`.

```haskell
data Version = Version Int Int Int deriving (Show)

version :: P Version
version =
  Version
    <$> number <* char '.'
    <*> number <* char '.'
    <*> number
```

Watch the type shrink as each field is filled:

```
ghci> :t Version
Version :: Int -> Int -> Int -> Version
ghci> :t Version <$> number
Version <$> number :: P (Int -> Int -> Version)
ghci> :t Version <$> number <* char '.'
Version <$> number <* char '.' :: P (Int -> Int -> Version)
ghci> :t Version <$> number <*> number
Version <$> number <*> number :: P (Int -> Version)
```

### Precedence as grammar levels

Each precedence level is one rule whose operands come from the next tighter level. `&` binds tighter than `|` simply because `orE` is built from `andE`s.

A level parses one operand, then `many` (operator, operand) pairs. Folding those pairs from the left gives left associativity; folding from the right gives right associativity. That's all `chainl1` is.

```haskell
orE, andE, bit :: P Bool
orE = foldl (||) <$> andE <*> many (char '|' *> andE)
andE = foldl (&&) <$> bit <*> many (char '&' *> bit)
bit =
  (False <$ char '0')
    <|> (True <$ char '1')
    <|> (char '(' *> orE <* char ')')

minusL, minusR :: P Int
minusL = foldl (-) <$> number <*> many minusNumber
minusR =
  foldr1 (-) <$> ((:) <$> number <*> many minusNumber)

minusNumber :: P Int
minusNumber = char '-' *> number

main :: IO ()
main = do
  shapes
  print (Port <$> name "clk" <*> width 1)
  print (Port <$> name "" <*> width 8)
  print (Port <$> name "bus" <*> width 99)
  print (runP version "1.4.2-rc")
  print (runP version "1.x")
  print (map (runP orE) ["1&0|0", "1&(0|1)", "0|0&1"])
  print (runP minusL "8-3-2", runP minusR "8-3-2")
```

Output:

```
Just 3
Left "no"
[2,3,4]
22
Just (Port "clk" 1)
Nothing
Nothing
Just (Version 1 4 2,"-rc")
Nothing
[Just (False,""),Just (True,""),Just (False,"")]
(Just (3,""),Just (7,""))
```

`8-3-2` is 3 when folded from the left, and 7 from the right. Mini's arithmetic must give 3.

### Errors that point at the right token

`P` above only says "no". Your `Parser` returns a `ParseError`: a position, the labels it would have accepted there, and the token it found. Two rules make those errors useful.

First, when both sides of `<|>` fail, keep the error that got *further* into the input. At the same position, merge their expectations. That combination is associative, so `ParseError` is a `Semigroup`.

Second, a *successful* parse remembers the furthest error it met on the way, its *hint*. Without hints, `1 + * 2` reports the wrong place. `many` tries "operator then operand", the operand fails at `*`, and `many` stops having parsed just `1`. The top level then complains about `+` ("expected end of input").

With the hint carried along, the deeper failure at `*` wins:

```
1:5: expected expression, found '*'
```

### Summary

- **Map the result**: `fmap`, `<$>`, `<$`.
- **Sequence and combine**: `pure`, `<*>`, `<*`, `*>`.
- **Choice and failure**: `<|>`, `empty`.
- **Repetition**: `many`, `some`, `optional`.
- **Merge two failures**: `<>` on `ParseError`.

## Your task

Write **`src/Mini/Parser/Core.hs`** and **`src/Mini/Parser.hs`**. The Core starter declares the types; its instance methods and combinators are `undefined`.

Don't write a `Monad` instance yet. Everything in this stage is possible with `Applicative` alone, and stage 4 shows what `Monad` adds.

```haskell
module Mini.Parser.Core
  ( Parser, ParseError (..), Reply (..)
  , runParser, parse, renderError
  , satisfy, sym, keyword, identifier, integer
  , eof, (<?>)
  , sepBy, sepBy1, chainl1, between
  , Alternative (..), optional
  ) where

data ParseError
  = Mismatch
      { errPos :: Pos
      , expected :: [String]
      , found :: String
      }
  | Custom { errPos :: Pos, reason :: String }
  deriving (Eq, Show)

instance Semigroup ParseError
renderError :: ParseError -> String

-- result, rest of input, furthest error seen
data Reply a
  = Ok a [Located Token] (Maybe ParseError)
  | Err ParseError

newtype Parser a = Parser
  {runParser :: [Located Token] -> Reply a}

instance Functor Parser
instance Applicative Parser
instance Alternative Parser
```

```haskell
-- label, then matcher
satisfy :: String -> (Token -> Maybe a) -> Parser a

sym :: String -> Parser ()        -- TSym s
keyword :: String -> Parser ()    -- TKeyword k
identifier :: Parser String
integer :: Parser Integer
eof :: Parser ()                  -- TEnd

infix 0 <?>
(<?>) :: Parser a -> String -> Parser a

sepBy, sepBy1 :: Parser a -> Parser s -> Parser [a]
chainl1
  :: Parser a -> Parser (a -> a -> a) -> Parser a
between
  :: Parser open -> Parser close -> Parser a
  -> Parser a
parse
  :: Parser a -> [Located Token]
  -> Either ParseError a
```

```haskell
module Mini.Parser (expr, parseExpr) where

expr :: Parser Expr

-- parse expr . lexMini
parseExpr :: String -> Either ParseError Expr
```

1. **Semigroup.** A `Custom` error wins over anything; if both are `Custom`, the left one wins. Otherwise the error with the larger `errPos` wins. At equal positions the result keeps the left error's `found`, and both `expected` lists, left first, without duplicates.
2. **renderError.** A `Mismatch` renders as `L:C: expected A, B or C, found X`. One label is `expected A`, and two are `A or B`. A `Custom` renders as `L:C: reason`. `found` comes from `describe`, so it reads `'*'`, `'in'` or `end of input`.
3. **satisfy label match.** It looks at the next token. If `match` gives `Just a`, the result is `Ok a rest Nothing`. Otherwise it's `Err (Mismatch p [label] (describe t))` at that token's position.
4. **Labels.** `sym s` is labelled `'s'`, with the quotes, and `keyword k` is `'k'`. Then `identifier`, `integer`, and `end of input` for `eof`.
5. **pure and `<*>`.** `pure a` consumes nothing and has no hint. `pf <*> pa` runs `pf`, then `pa` on the rest, and the hints of both combine with `<>` (`Maybe ParseError` is a semigroup too). If `pa` fails, its error is combined with `pf`'s hint. `fmap` never changes the input or the hints.
6. **`<|>`.** `p <|> q` returns `p`'s success unchanged. If `p` fails with `e1`, it runs `q` on the *same* input. If `q` succeeds, its hint becomes `e1` combined with `q`'s own hint. If `q` fails with `e2`, the error is `e1 <> e2`. `empty` fails at the current token with no expectations.
7. **`<?>`.** `p <?> label` replaces a `Mismatch`'s expectations with `[label]`, but only if `p` failed (or succeeded with a hint) *at the position where it started*. Errors further in are left alone.
8. **parse.** `parse p` runs `p <* eof` and drops the hint.
9. **chainl1.** `chainl1 p op` parses `p (op p)*` and combines left to right. Write it with `foldl` over `many`; it needs no `Monad`.
10. **Grammar.** Loosest first:

    ```
    expr  ::= 'let' IDENT '=' expr 'in' expr
            | 'if' expr 'then' expr 'else' expr
            | or
    or    ::= and ('||' and)*
    and   ::= cmp ('&&' cmp)*
    cmp   ::= add (cmpop add)?
    cmpop ::= '==' | '!=' | '<' | '<=' | '>' | '>='
    add   ::= mul (('+' | '-') mul)*
    mul   ::= unary (('*' | '/' | '%') unary)*
    unary ::= '-' unary | 'not' unary | atom
    atom  ::= INT | 'true' | 'false' | IDENT
            | '(' expr ')'
    ```

    Every binary operator associates to the left, except comparisons. `cmp` allows at most one, so `1 < 2 < 3` is an error.

11. **Grammar labels.** Every operator parser is labelled `operator`. Each operand of `* / %` is labelled `expression`, and so is `expr` itself.
12. **No negative literals.** The parser never produces a negative `IntE`: `-3` is `Unary Neg (IntE 3)`. Together with stage 2's printer, that makes `parseExpr (pretty e) == Right e` hold for every tree the parser can produce.

Examples. The results are reformatted to fit:

```
ghci> parseExpr "not a && b || c"
Right
  (Binary Or
     (Binary And (Unary Not (Var "a")) (Var "b"))
     (Var "c"))
ghci> parseExpr "10 - 4 - 3"
Right
  (Binary Sub
     (Binary Sub (IntE 10) (IntE 4))
     (IntE 3))
```

Errors, through a small helper:

```
ghci> let see = putStrLn . either renderError pretty
ghci> see (parseExpr "1 + * 2")
1:5: expected expression, found '*'
ghci> see (parseExpr "let x = 1")
1:10: expected operator or 'in', found end of input
ghci> see (parseExpr "(1 + 2")
1:7: expected operator or ')', found end of input
ghci> see (parseExpr "1 < 2 < 3")
1:7: expected operator or end of input, found '<'
ghci> see (parseExpr "x +\n  (y * )")
2:8: expected expression, found ')'
```

## What the checks test

- **Semigroup**: the three rules on hand-made errors, and associativity on a table of triples. A failure usually means positions are compared the wrong way round, or `Custom` doesn't win from the right.
- **renderError**: one, two and three labels; `Custom`; end of input. A failure usually means the list is joined with "or" everywhere.
- **primitives**: each primitive on matching and non-matching tokens, with exact errors. A failure usually means a label is missing its quotes, or the wrong token's position is used.
- **Functor and Applicative**: `fmap` and `<*>` thread the input; `<*` and `*>` keep the right result; the identity law on samples. A failure usually means the right-hand parser ran on the original input instead of the rest.
- **Alternative**: backtracking on failure, `many`, `some`, `optional` and `empty`. A failure usually means `<|>` ran `q` on the rest of the input.
- **hints**: `1 + * 2` reports 1:5, not 1:3. A failure usually means a hint is dropped in `<*>` or `<|>`.
- **labels**: `<?>` relabels only errors at the start position. A failure usually means the label was applied to deeper errors too.
- **combinators**: `sepBy` with none, one and many; `sepBy1`; `between`; `chainl1`'s associativity. A failure usually means `chainl1` folds from the right.
- **precedence table**: 25 sources and their trees, covering every level, both associativities, unary operators, nesting, and `let`/`if` as operands. A failure usually means a level is built from the wrong next level.
- **error positions**: position, found token and one expected label for broken inputs like those above. The checks only require the label to be *among* the expected ones, because stage 6 adds more.
- **round trip on a corpus**: `parseExpr (pretty e) == Right e` for 40 hand-written trees, and `pretty` of a parse for 20 sources. A failure usually means the printer and parser disagree on a level or on spacing.

Stage 1 and 2 checks run first.

## Run it by hand

```
cabal repl
```

```
ghci> parseExpr "let x = 2 in x * (3 + 4)"
ghci> either renderError pretty (parseExpr "(1+2)*3")
ghci> import qualified Data.Map.Strict as Map
ghci> let Right e = parseExpr "if 1 < 2 then 10 else 20"
ghci> eval Map.empty e
```

Mini now reads source text, so this is already a calculator. Try your own expressions and compare `pretty` of the result with what you typed.

## When it goes wrong

- **`cabal repl` or a check hangs**: `many p` where `p` can succeed without consuming a token, such as `many (optional x)`. Each `many` operand must consume something or fail. Compiled checks may report `<<loop>>` instead.
- **"No instance for ‘Monad Parser’ arising from a do statement"**: a `do` block or a `>>=` in `Parser.hs`. Stage 3 has no `Monad`, so rewrite it with `<$>`, `<*>`, `<*` and `*>`. `]d` jumps to the spot.
- **Errors point one token too early**: a hint is being dropped. Check `<*>` when its right side fails, and `<|>` when its right side succeeds.
- **"Ambiguous occurrence" for `optional`, `many` or `some`**: you imported `Control.Applicative` in full *and* defined your own. Export them from `Mini.Parser.Core` once, as the interface shows. Don't re-export all of `Control.Applicative`: it also brings in a type called `Const`, which collides with names you may add later.
- **The wrong tree, with no error**: print the parse of the smallest failing input and compare it with the grammar. `K` on a parser name shows its type, which tells you which level it is.

## Go deeper

*Learn You a Haskell*: "Functors redux", "Applicative functors", "The newtype keyword" and "Monoids" (your error merge is a semigroup). Open it with `learn docs haskell` or `<leader>lD`.

```
~/learn/docs/haskell/lyah/source_md/
  functors-applicative-functors-and-monoids.md
```

The base reference. `Control-Applicative.html` has `Alternative`, `many`, `some`, `optional` and `liftA2`. `Data-Functor.html` has `<$`, `$>` and `<&>`.

```
~/learn/docs/haskell/base-4.22.0.0-docs/
  Control-Applicative.html
  Data-Functor.html
  Data-Semigroup.html
  Text-ParserCombinators-ReadP.html
```

`ReadP` is a parser combinator library inside base, with its own `chainl1`, `sepBy` and `between`. Its `+++` is symmetric choice: it keeps every parse, not just the first.

Real parsers to read. Once fetched, each repository lives under:

```
~/learn/projects/haskell/<name>/
```

- **shellcheck**: imports Parsec, hiding its `<?>` to define its own, as you just did. Search for this line: it's your `or` rule, for `[[ … ]]` conditions.

  ```haskell
  readCondOr = chainl1 readCondAnd readCondAndOp
  ```

  ```
  src/ShellCheck/Parser.hs
  ```

- **pandoc**: a whole Markdown dialect as combinators, in this parser type:

  ```haskell
  type MarkdownParser m =
    ParsecT Sources ParserState m
  ```

  ```
  src/Text/Pandoc/Readers/Markdown.hs
  ```

- **dhall-haskell**: look for `<?> "expression"` and `makeOperatorExpression`, its precedence climbing.

  ```
  dhall/src/Dhall/Parser/Expression.hs
  ```

- **elm-compiler**: its `newtype Parser x a` takes four continuations: consumed ok, empty ok, consumed error, empty error. That's *committed choice*: once a branch consumes input, `<|>` doesn't try the next one. It's faster than backtracking with hints, and gives precise errors without them.

  ```
  compiler/src/Parse/Primitives.hs
  ```

- **bsc**: combinators from before `Applicative` existed (`|||` for choice, `.>` for map), and the parser that uses them.

  ```
  src/comp/Libs/Parse.hs
  src/comp/Parser/Classic/CParser.hs
  ```

- **ghc**: the generated-parser approach, for contrast.

  ```
  compiler/GHC/Parser.y
  ```

Stretch goals (unchecked):

1. Add `chainr1` and a right-associative power operator `^` above `*`. Which existing checks would break if you got the associativity wrong?
2. Write the same expression grammar with **parsec** (installed), directly over characters, using `buildExpressionParser` from `Text.Parsec.Expr`. Compare its error for `1 + * 2` with yours, and find where it needs `try`.
3. Change `<|>` to committed choice, as in Elm and Parsec: track whether a branch consumed input, and don't backtrack if it did. Which of your error checks get better, and which now need `try`?
