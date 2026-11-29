# Stage 3 · Parsing: Functor, Applicative and Alternative from scratch

At the end of this stage `parseExpr "let x = 2 in x * (3 + 4)"` returns the syntax tree from
stage 2. A mistake comes back as `1:5: expected expression, found '*'`, pointing at the token that
broke it.

## Where this shows up for real

There are two ways to get a parser. One is to write a grammar file and generate the parser, which
is what GHC does with Happy (`compiler/GHC/Parser.y`) and PureScript with `CST/Parser.y`. The other
is to write the parser as ordinary code built from small parsers combined by functions. ShellCheck,
Pandoc and Dhall do that with Parsec-style libraries, and Elm with a parser type of its own. The
second way has no generator step and no separate grammar language. The grammar is a set of Haskell
definitions that read like BNF, and it can use every abstraction the language has: a parser for
"a comma-separated list of X" is a function that takes the parser for X.

That style works because a parser is a *value* of type `Parser a`, "something that consumes tokens
and produces an `a`". It is a `Functor`, an `Applicative` and an `Alternative`, the same classes
`Maybe` and lists belong to. Once you write those three instances for your `Parser`, the standard
library's `many`, `some`, `optional` and `traverse` work on it for free. The hard part in practice
is errors. A parser that only says "no" is useless on a 300-line file, so your `Parser` keeps
track of the furthest point it reached and what it would have accepted there. Every serious
combinator library has had to solve this.

## What you'll learn

- **Functor:** `fmap` changes what a parser returns without changing what it consumes.
- **Applicative:** run independent parsers in sequence and combine their results. Currying is why `f <$> p <*> q <*> r` works for any number of arguments.
- **`<$`, `<*`, `*>`:** sequence everything and keep only the results you care about, so punctuation disappears from the code.
- **Alternative:** choice (`<|>`) and failure (`empty`), which give you `many`, `some` and `optional`.
- **Semigroup:** an associative way to combine two errors, so errors from different branches merge cleanly.
- **Precedence climbing with `chainl1`:** one grammar rule per precedence level, with left associativity from a `foldl`.
- **Labels (`<?>`):** turn "expected '(' or integer or identifier or …" into "expected expression".

## Concepts, worked through

The snippets form `Applicative.hs`; `runghc -XGHC2024 Applicative.hs` prints the output at the end.

**Functor: change the value, keep the shape.** `fmap f` applied to `Just 2` gives `Just 3`, applied
to `Left "no"` gives `Left "no"` unchanged, and applied to a list maps every element. Functions are
functors too: `fmap (* 2) (+ 10)` is composition. For a parser, `fmap f p` consumes exactly what
`p` consumes and returns `f` of its result.

```haskell
import Control.Applicative (Alternative (..))
import Data.Char (isDigit)

shapes :: IO ()
shapes = do
  print (fmap (+ 1) (Just 2), fmap (+ 1) (Left "no" :: Either String Int), fmap (+ 1) [1, 2, 3])
  print ((fmap (* 2) (+ 10)) 1)
```

**Applicative: apply a function that is itself in the box.** `fmap` can't handle a two-argument
function over two boxed values. `Port <$> name n` gives `Maybe (Int -> Port)`, a function inside a
`Maybe`, and `<*>` applies it to the next boxed argument. Any `Nothing` along the way makes the
whole thing `Nothing`. This is currying at work: a constructor with *k* fields takes one argument
at a time, so `<$>` followed by *k − 1* `<*>`s works for any *k*.

```haskell
data Port = Port String Int deriving (Show)

name :: String -> Maybe String
name s = if null s then Nothing else Just s

width :: Int -> Maybe Int
width w = if w > 0 && w <= 64 then Just w else Nothing
```

**A parser from scratch.** Here is a character-level parser that fails with `Nothing`, the same
idea as your token-level `Parser` with simpler errors. Note what `<*>` does with the input: run the
function-parser, then run the argument-parser *on what's left*. That threading of the rest of the
input is the whole trick. `<|>` tries the second parser on the *original* input when the first
fails.

```haskell
newtype P a = P { runP :: String -> Maybe (a, String) }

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
`many v = some v <|> pure []` and `some v = (:) <$> v <*> many v`. One gotcha: if `v` can succeed
without consuming anything, `many v` never stops.

**Sequencing and throwing results away.** `p <* q` runs both and keeps `p`'s result; `p *> q`
keeps `q`'s; `x <$ p` runs `p` and returns `x`. Watch the types shrink as each field is filled
(this is the ghci output for the prefixes of `version`):

```haskell
data Version = Version Int Int Int deriving (Show)

version :: P Version
version = Version <$> number <* char '.' <*> number <* char '.' <*> number
```

```
Version                         :: Int -> Int -> Int -> Version
Version <$> number              :: P (Int -> Int -> Version)
Version <$> number <* char '.'  :: P (Int -> Int -> Version)
Version <$> number <*> number   :: P (Int -> Version)
```

**Precedence as grammar levels.** Each precedence level is one rule whose operands come from the
next tighter level, so `&` binds tighter than `|` simply because `orE` is built from `andE`s. A
level parses one operand, then `many` (operator, operand) pairs. Folding those pairs from the left
gives left associativity; folding from the right gives right associativity. That is all `chainl1`
is.

```haskell
orE, andE, bit :: P Bool
orE = foldl (||) <$> andE <*> many (char '|' *> andE)
andE = foldl (&&) <$> bit <*> many (char '&' *> bit)
bit = (False <$ char '0') <|> (True <$ char '1') <|> (char '(' *> orE <* char ')')

minusL, minusR :: P Int
minusL = foldl (-) <$> number <*> many (char '-' *> number)
minusR = foldr1 (-) <$> ((:) <$> number <*> many (char '-' *> number))

main :: IO ()
main = do
  shapes
  print (Port <$> name "clk" <*> width 1, Port <$> name "" <*> width 8, Port <$> name "bus" <*> width 99)
  print (runP version "1.4.2-rc", runP version "1.x")
  print (runP orE "1&0|0", runP orE "1&(0|1)", runP orE "0|0&1")
  print (runP minusL "8-3-2", runP minusR "8-3-2")
```

```
(Just 3,Left "no",[2,3,4])
22
(Just (Port "clk" 1),Nothing,Nothing)
(Just (Version 1 4 2,"-rc"),Nothing)
(Just (False,""),Just (True,""),Just (False,""))
(Just (3,""),Just (7,""))
```

`8-3-2` is 3 when folded from the left and 7 from the right. Mini's arithmetic must give 3.

**Errors that point at the right token.** `P` above only says "no". Your `Parser` returns a
`ParseError`: a position, the labels it would have accepted there, and the token it found. Two
rules make those errors useful. First, when both sides of `<|>` fail, keep the error that got
*further* into the input, and at the same position merge their expectations. That combination is
associative, so `ParseError` is a `Semigroup`. Second, a *successful* parse remembers the furthest
error it met on the way, its *hint*. Without hints, `1 + * 2` reports the wrong place. `many`
tries "operator then operand", the operand fails at `*`, so `many` stops having parsed just `1`.
The top level then complains about `+` ("expected end of input"). With the hint carried along, the
deeper failure at `*` wins: "1:5: expected expression, found '*'".

| idea | operator | type, for a parser `f` |
|---|---|---|
| map the result | `fmap`, `<$>`, `<$` | `(a -> b) -> f a -> f b` |
| sequence and combine | `pure`, `<*>`, `<*`, `*>` | `f (a -> b) -> f a -> f b` |
| choice, failure | `<|>`, `empty` | `f a -> f a -> f a` |
| repetition | `many`, `some`, `optional` | `f a -> f [a]`, `f a -> f (Maybe a)` |
| merge errors | `<>` | `ParseError -> ParseError -> ParseError` |

## Your task

Write **`src/Mini/Parser/Core.hs`** (the starter declares the types; the instance methods and
combinators are `undefined`) and **`src/Mini/Parser.hs`**. Don't write a `Monad` instance yet:
everything in this stage is possible with `Applicative` alone, and stage 4 shows what `Monad` adds.

```haskell
module Mini.Parser.Core
  ( Parser, ParseError (..), Reply (..), runParser, parse, renderError
  , satisfy, sym, keyword, identifier, integer, eof, (<?>)
  , sepBy, sepBy1, chainl1, between, Alternative (..), optional
  ) where

data ParseError
  = Mismatch { errPos :: Pos, expected :: [String], found :: String }
  | Custom { errPos :: Pos, reason :: String }          -- used from stage 4 on
  deriving (Eq, Show)

instance Semigroup ParseError
renderError :: ParseError -> String

data Reply a = Ok a [Located Token] (Maybe ParseError)   -- result, rest of input, furthest error seen
             | Err ParseError
newtype Parser a = Parser { runParser :: [Located Token] -> Reply a }

instance Functor Parser; instance Applicative Parser; instance Alternative Parser

satisfy    :: String -> (Token -> Maybe a) -> Parser a    -- label, matcher
sym        :: String -> Parser ()                         -- TSym s
keyword    :: String -> Parser ()                         -- TKeyword k
identifier :: Parser String
integer    :: Parser Integer
eof        :: Parser ()                                   -- TEnd
(<?>)      :: Parser a -> String -> Parser a              -- infix 0
sepBy, sepBy1 :: Parser a -> Parser s -> Parser [a]
chainl1    :: Parser a -> Parser (a -> a -> a) -> Parser a
between    :: Parser open -> Parser close -> Parser a -> Parser a
parse      :: Parser a -> [Located Token] -> Either ParseError a

module Mini.Parser (expr, parseExpr) where
expr      :: Parser Expr
parseExpr :: String -> Either ParseError Expr          -- parse expr . lexMini
```

1. **Semigroup.** A `Custom` error wins over anything (the left one if both are `Custom`). Otherwise the error with the larger `errPos` wins, and at equal positions the result keeps the left error's `found` and both `expected` lists, left first, without duplicates.
2. **`renderError`** gives `L:C: expected A, B or C, found X` (one label: `expected A`; two: `A or B`), or `L:C: reason` for `Custom`. `found` comes from `describe`, so it reads `'*'`, `'in'` or `end of input`.
3. **`satisfy label match`** looks at the next token. If `match` gives `Just a`, the result is `Ok a rest Nothing`; otherwise it's `Err (Mismatch p [label] (describe t))` at that token's position. Labels: `sym s` is `'s'` with quotes, `keyword k` is `'k'`, then `identifier`, `integer`, and `end of input` for `eof`.
4. **`pure a`** consumes nothing and has no hint. **`pf <*> pa`** runs `pf`, then `pa` on the rest. The hints of both combine with `<>` (`Maybe ParseError` is a semigroup too). If `pa` fails, its error is combined with `pf`'s hint. `fmap` never changes input or hints.
5. **`p <|> q`** returns `p`'s success unchanged. If `p` fails with `e1`, it runs `q` on the *same* input: if `q` succeeds, its hint becomes `e1` combined with `q`'s hint; if `q` fails with `e2`, the error is `e1 <> e2`. `empty` fails at the current token with no expectations.
6. **`p <?> label`**: if `p` fails, or succeeds with a hint, *at the position where it started*, replace that `Mismatch`'s expectations with `[label]`. Errors further in are left alone.
7. **`parse p`** runs `p <* eof` and drops the hint.
8. **`chainl1 p op`** parses `p (op p)*` and combines left to right. Write it with `foldl` over `many`; it needs no `Monad`.
9. **Grammar**, loosest first. Every operator parser is labelled `operator`, and each operand of `* / %` is labelled `expression`, as is `expr` itself:

   ```
   expr   ::= 'let' IDENT '=' expr 'in' expr | 'if' expr 'then' expr 'else' expr | or
   or     ::= and ('||' and)*                     left-assoc
   and    ::= cmp ('&&' cmp)*                     left-assoc
   cmp    ::= add (('=='|'!='|'<'|'<='|'>'|'>=') add)?     at most one: 1 < 2 < 3 is an error
   add    ::= mul (('+'|'-') mul)*                left-assoc
   mul    ::= unary (('*'|'/'|'%') unary)*        left-assoc
   unary  ::= '-' unary | 'not' unary | atom
   atom   ::= INT | 'true' | 'false' | IDENT | '(' expr ')'
   ```

10. The parser never produces a negative `IntE`: `-3` is `Unary Neg (IntE 3)`. Together with stage 2's printer, that makes `parseExpr (pretty e) == Right e` hold for every tree the parser can produce.

Example:

```
ghci> parseExpr "not a && b || c"
Right (Binary Or (Binary And (Unary Not (Var "a")) (Var "b")) (Var "c"))
ghci> parseExpr "10 - 4 - 3"
Right (Binary Sub (Binary Sub (IntE 10) (IntE 4)) (IntE 3))
ghci> mapM_ (putStrLn . either renderError pretty . parseExpr) ["1 + * 2", "let x = 1", "(1 + 2", "1 < 2 < 3", "x +\n  (y * )"]
1:5: expected expression, found '*'
1:10: expected operator or 'in', found end of input
1:7: expected operator or ')', found end of input
1:7: expected operator or end of input, found '<'
2:8: expected expression, found ')'
```

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| Semigroup | the three rules on hand-made errors, and associativity on a table of triples | positions compared the wrong way round, or `Custom` not winning from the right |
| renderError | one, two and three labels; `Custom`; end of input | the list joined with "or" everywhere |
| primitives | each primitive on matching and non-matching tokens, with exact errors | the label missing its quotes, or the wrong token position |
| Functor/Applicative | `fmap` and `<*>` thread the input; `<*`/`*>` keep the right result; the identity law on samples | the right parser run on the original input instead of the rest |
| Alternative | backtracking on failure, `many`/`some`/`optional`, `empty` | `<|>` running `q` on the rest of the input |
| hints | `1 + * 2` reports 1:5, not 1:3 | hints dropped in `<*>` or `<|>` |
| labels | `<?>` relabels only errors at the start position | the label applied to deeper errors too |
| combinators | `sepBy` (none, one, many), `sepBy1`, `between`, `chainl1` associativity | `chainl1` folding from the right |
| precedence table | 25 sources and their trees: every level, both associativities, unary, nesting, `let`/`if` as operands | a level built from the wrong next level |
| error positions | position, found token and one expected label for broken inputs (as above) | expected lists compared whole; the checks only require the label to be *among* them |
| round trip (corpus) | `parseExpr (pretty e) == Right e` for 40 hand-written trees, and `pretty` of a parse for 20 sources | printer and parser disagree on a level or on spacing |

Stage 1 and 2 checks run first.

## Run it by hand

```
cabal repl
ghci> parseExpr "let x = 2 in x * (3 + 4)"
ghci> either renderError pretty (parseExpr "(1 + 2) * 3")
ghci> import qualified Data.Map.Strict as Map
ghci> parseExpr "if 1 < 2 then 10 else 20" >>= either (Left . show) Right . eval Map.empty
```

Mini now reads source text, so this is a calculator already. Try your own expressions and compare
`pretty` of the result with what you typed.

## When it goes wrong

- **`cabal repl` or a check hangs.** `many p` where `p` can succeed without consuming a token, for example `many (optional x)`. Each `many` operand must consume something or fail. Compiled checks may report `<<loop>>` instead.
- **"No instance for ‘Monad Parser’ arising from a do statement".** A `do` block in `Parser.hs`, or a `>>=`. Stage 3 has no `Monad`; rewrite it with `<$>`, `<*>`, `<*` and `*>`. GHC says exactly where (`]d`).
- **Errors point one token too early.** A hint is being dropped somewhere: check `<*>` when its right side fails, and `<|>` when its right side succeeds.
- **"Ambiguous occurrence"** for `optional`, `many` or `some`. You imported `Control.Applicative` in full *and* defined your own. Export them from `Mini.Parser.Core` once, as the interface shows. Avoid re-exporting all of `Control.Applicative`: it also brings in a type called `Const`, which collides with names you may add later.
- **The wrong tree, with no error.** Print the parse of the smallest failing input and compare it with the grammar table. `K` on a parser name shows its type, which tells you which level it is.

## Go deeper

- *Learn You a Haskell*, `~/learn/docs/haskell/lyah/source_md/functors-applicative-functors-and-monoids.md`: "Functors redux", "Applicative functors", "The newtype keyword" and "Monoids" (your error merge is a semigroup). `learn docs haskell` / `<leader>lD`.
- Base reference, `~/learn/docs/haskell/base-4.22.0.0-docs/`: `Control-Applicative.html` (`Alternative`, `many`, `some`, `optional`, `liftA2`), `Data-Functor.html` (`<$`, `$>`, `<&>`), `Data-Semigroup.html`, and `Text-ParserCombinators-ReadP.html`. That last one is a parser combinator library inside base, with its own `chainl1`, `sepBy` and `between`. Note that its `+++` returns *all* parses rather than the first.
- Real parsers, from `~/learn/projects/haskell/<name>` once fetched:
  - **shellcheck**: `src/ShellCheck/Parser.hs` imports Parsec, hiding its `<?>` to define its own, as you just did. Search for `readCondOr = chainl1 readCondAnd readCondAndOp`: that's your `or` rule for `[[ … ]]` conditions.
  - **pandoc**: `src/Text/Pandoc/Readers/Markdown.hs`, `type MarkdownParser m = ParsecT Sources ParserState m`, a whole Markdown dialect as combinators.
  - **dhall-haskell**: `dhall/src/Dhall/Parser/Expression.hs`. Look for `<?> "expression"` and `makeOperatorExpression`, its precedence climbing.
  - **elm-compiler**: `compiler/src/Parse/Primitives.hs`. Its `newtype Parser x a` takes four continuations, "consumed ok / empty ok / consumed err / empty err". That's the *committed choice* design: once a branch consumes input, `<|>` doesn't try the next one. It's faster than backtracking with hints, and gives precise errors without them.
  - **bsc**: `src/comp/Libs/Parse.hs`, combinators from before `Applicative` existed (`|||` for choice, `.>` for map), used by `src/comp/Parser/Classic/CParser.hs`.
  - **ghc**: `compiler/GHC/Parser.y`, the generated-parser approach, for contrast.
- Stretch goals (unchecked):
  1. Add `chainr1` and a right-associative power operator `^` above `*`. Which existing checks would break if you got the associativity wrong?
  2. Write the same expression grammar with **parsec** (installed: `Text.Parsec`, `Text.Parsec.Expr`'s `buildExpressionParser`) directly over characters. Compare its error for `1 + * 2` with yours, and find where it needs `try`.
  3. Change `<|>` to committed choice, as in Elm and Parsec: track whether a branch consumed input, and don't backtrack if it did. Which of your error checks get better, and which need `try`?
