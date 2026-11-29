# Stage 1 · Pipelines: a lexer

At the end of this stage `lexMini` turns Mini source text into a list of tokens, each tagged with the line and column where it starts. It works even on an input that never ends.

## Where this shows up for real

Every language tool starts by cutting characters into tokens: compilers, linters like ShellCheck and hadolint, formatters, the SystemVerilog front end in your editor. Their error messages are only as good as the positions the lexer records. "Unexpected `*` at 12:9" is useful; "syntax error" is not.

In C you would write one loop with a cursor, a `line` and a `col` counter, and a `switch` on the current character. Every concern is tangled into that loop: skipping comments, tracking newlines, `<` versus `<=`, `let` versus `letter`. Each one is a place for an off-by-one.

In Haskell the same lexer is a **pipeline of small functions over lists**. `scanl` works out every character's position, `foldr` removes comments, `zip` pairs characters with positions, and `span` cuts the pairs into tokens. Each piece is a few lines, has an obvious type, and can be tried on its own in ghci.

Haskell lists are lazy, so the pipeline streams. Each stage produces output as soon as it has read enough input, like a Unix pipe. That's why one check feeds the lexer an endless input and expects the first three tokens back.

## What you'll learn

- **Currying and partial application**: every Haskell function takes one argument, so `clamp 0 255` is already a useful function.
- **Sections**: `(/= '#')` and ``(`elem` keywords)`` are operators with one side filled in, ready for `filter` or `span`.
- **Composition (`.`, `$`) and point-free style**: a pipeline is a chain of functions, and its shape is visible at a glance.
- **`map`, `filter`, `zip`, `zipWith`**: whole-list operations replace index loops and their off-by-ones.
- **`foldr`**: the universal list function. Any single pass over a list is a `foldr`, and with a lazy step it works on infinite lists.
- **`foldl'` and `scanl`**: strict accumulation (digits to a number), and an accumulation that keeps every step (positions).
- **`span` and `break`**: split a list where a predicate stops holding. It's the core move of any lexer.

## Concepts, worked through

All the snippets in this section form one file, `Pipelines.hs`. The output is at the end. Run it with:

```
runghc -XGHC2024 Pipelines.hs
```

### One argument at a time

`clamp :: Int -> Int -> Int -> Int` reads as `Int -> (Int -> (Int -> Int))`. Give it one `Int` and you get back a function waiting for the next. Writing `clamp 0 255` is *partial application*: nothing special happens, you just stop early.

```haskell
import Data.List (isInfixOf)

clamp :: Int -> Int -> Int -> Int
clamp lo hi x = max lo (min hi x)

toByte :: Int -> Int
toByte = clamp 0 255
```

ghci shows the type shrinking one argument at a time:

```
ghci> :t clamp 0
clamp 0 :: Int -> Int -> Int
ghci> :t clamp 0 255
clamp 0 255 :: Int -> Int
```

### Sections

A section fills in one side of an infix operator: `(/ 2)` halves, `(2 /)` divides 2 by its argument. Backticks turn a function into an operator, so it can be sectioned too.

One gotcha: `(- 1)` is the number minus one, not "subtract one". Write `subtract 1`.

```haskell
isVowel :: Char -> Bool
isVowel = (`elem` "aeiou")
```

### Composition and point-free style

`(f . g) x = f (g x)`, so a pipeline reads right to left. `$` is application with the lowest precedence: `f $ g $ h x` is `f (g (h x))`.

Defining a function without naming its argument is called *point-free*. It reads well for pipelines and badly for anything that uses an argument twice. HLS offers hlint's "Eta reduce" as a code action when it applies.

```haskell
errorLines :: String -> [Int]
errorLines =
  map fst
    . filter (isInfixOf "ERROR" . snd)
    . zip [1 ..]
    . lines
```

`zip [1 ..]` pairs each line with an infinite list of numbers. `zip` stops at the shorter list, so the infinite one is never a problem.

### zipWith

`zipWith` combines two lists element by element. Zipping a list with its own tail gives neighbouring pairs, here the gaps between timestamps:

```haskell
gaps :: [Int] -> [Int]
gaps ts = zipWith (-) (drop 1 ts) ts
```

### foldr, the universal list function

`foldr f z [a, b, c]` is `f a (f b (f c z))`: it replaces every `(:)` with `f` and the final `[]` with `z`. `map`, `filter`, `any`, `length` and `concat` are all `foldr` with a particular `f`.

If `f` can return without looking at its second argument, the rest of the list is never evaluated. So `foldr` can work on an infinite list:

```haskell
mapR :: (a -> b) -> [a] -> [b]
mapR f = foldr (\x acc -> f x : acc) []

filterR :: (a -> Bool) -> [a] -> [a]
filterR p =
  foldr (\x acc -> if p x then x : acc else acc) []

anyR :: (a -> Bool) -> [a] -> Bool
anyR p = foldr (\x acc -> p x || acc) False
```

`anyR (> 1000) [1 ..]` returns `True`. `||` stops at the first `True`, so the unread tail of `[1 ..]` is never built. That property is what makes your comment stripper stream.

### foldl' and scanl

To build *one* value from a list where every element matters (a sum, or a number from its digits), use `foldl'`. It's in the Prelude since GHC 9.10, and it's strict in its accumulator. Plain `foldl` first builds a chain of unevaluated `(+)` thunks, which can exhaust memory on long lists.

`scanl` is a fold that returns every intermediate accumulator, starting value included. Its result is one element longer than the input.

### span and break

`span p xs` splits `xs` into the longest prefix whose elements satisfy `p`, and the rest. `break p` is `span (not . p)`. A lexer is mostly `span`: digits while `isDigit`, name characters while `isIdentChar`.

```haskell
keyValue :: String -> (String, String)
keyValue s = (k, drop 1 rest)
  where
    (k, rest) = break (== '=') s

main :: IO ()
main = do
  print (map toByte [-5, 100, 300])
  print (filter isVowel "functional")
  print (map (subtract 1) [10, 20 :: Int])
  print (errorLines "ok\nERROR: bus\nwarn\nERROR: x")
  print (gaps [10, 15, 27, 30])
  print (mapR (* 2) [1, 2, 3 :: Int])
  print (filterR even [1 .. 10 :: Int])
  print (anyR (> 1000) [1 :: Int ..])
  print (foldl' (+) 0 [1 .. 100 :: Int])
  print (scanl (+) 0 [5, -3, 10 :: Int])
  print (keyValue "width=32", keyValue "flag")
```

Output of the whole file:

```
[0,100,255]
"uioa"
[9,19]
[2,4]
[5,12,3]
[2,4,6]
[2,4,6,8,10]
True
5050
[0,5,2,12]
(("width","32"),("flag",""))
```

### Two gotchas

`unlines (lines s)` is not always `s`. `lines` forgets whether the text ended in a newline, and `unlines` always adds one.

GHC 9.14's `-Wall` warns about `head` and `tail` (`-Wx-partial`), because they crash on `[]`. Pattern matching or `drop 1` is safer.

### Summary

| tool | use it for |
|---|---|
| `(.)`, `($)` | pipelines, fewer parentheses |
| `foldr` | any single pass; lazy |
| `foldl'` | strict accumulation |
| `scanl` | every intermediate value |
| `span`, `break` | cut a prefix off a list |
| `zip`, `zipWith` | walk two lists together |

## Your task

Edit **`src/Mini/Lexer.hs`**. The starter has every signature, with `undefined` bodies.

Read but don't edit **`src/Mini/Token.hs`**. Don't edit `mini.cabal`, the `.ghci` files or anything in `tests/`: `learn` refreshes those at every start and check.

This is the part of `Token.hs` you need:

```haskell
data Pos = Pos { line :: Int, col :: Int }
  deriving (Eq, Ord, Show)

data Located a = Located { pos :: Pos, unLoc :: a }
  deriving (Eq, Show)

data Token
  = TInt Integer
  | TIdent String
  | TKeyword String
  | TSym String
  | TBad Char  -- reported later, by the parser
  | TEnd       -- always the last token
  deriving (Eq, Show)

-- let rec in if then else true false not
-- var print while def
keywords :: [String]

-- longest first:
-- == != <= >= && || := -> + - * / % < > = ( ) { } ; \
symbols :: [String]

-- for error messages: "'*'", "'let'", "end of input"
describe :: Token -> String

-- "3:14"
showPos :: Pos -> String
```

What you write:

```haskell
module Mini.Lexer
  ( advance, positions, stripComments
  , tokenize, lexMini, excerpt
  ) where

advance :: Pos -> Char -> Pos
positions :: String -> [Pos]
stripComments :: String -> String

-- the first argument is the end-of-input position
tokenize :: Pos -> [(Pos, Char)] -> [Located Token]

lexMini :: String -> [Located Token]
excerpt :: String -> Pos -> String
```

1. `advance p '\n'` is the start of the next line (column 1). Any other character, a tab included, moves one column right.
2. `positions s` has `length s + 1` elements. Element `i` is where character `i` starts; the last is the position just after the text. `positions ""` is `[Pos 1 1]`. Write it with `scanl`.
3. `stripComments` deletes every comment and changes nothing else. A comment runs from `#` to the end of its line, not including the newline. So `stripComments "a # c\nb"` is `"a \nb"`, and `stripComments "# only"` is `""`. Only line tails go, so every remaining character keeps its position.
4. `tokenize end pairs` skips whitespace (`isSpace`). At each other character it produces exactly one token, located at that character:
   - A maximal run of digits is a `TInt`. Convert it with `foldl'`. `"007"` is `TInt 7`, and any size works because it's an `Integer`. `12abc` is two tokens: `TInt 12`, `TIdent "abc"`.
   - A letter or `_` starts a name, which continues with letters, digits, `_` and `'`. A name equal to a keyword is a `TKeyword`, otherwise a `TIdent`. Read the whole name first: `letter` is one `TIdent`.
   - Otherwise the first entry of `symbols` that is a prefix of the remaining text is a `TSym`. The list is ordered longest first, so `<=` beats `<`, `->` beats `-`, and `x--1` is `x`, `-`, `-`, `1`.
   - Anything else is `TBad c` for that one character, and lexing continues.
   - When the pairs run out, the result ends with exactly one `Located end TEnd`.
5. `lexMini src` strips comments, pairs each character with its position, and tokenizes. The end position is the last element of `positions`. Whitespace-only input gives just the end token: `lexMini "  "` is `[Located (Pos 1 3) TEnd]`.
6. `lexMini` must stream: `take 3 (lexMini (cycle "x "))` returns three `TIdent "x"` tokens. Nothing may need the whole input before producing the first token.
7. `excerpt src (Pos l c)` is two lines joined by `"\n"`, with no trailing newline. The first is two spaces and line `l` of `src`. The second is two spaces, `c - 1` spaces and `^`. A line past the end shows as empty. Stage 5 prints this under every error message.

Example: whitespace is skipped, `@` becomes a bad token, and the end token sits one column past `b`.

```
ghci> mapM_ print (lexMini "a\n  @ <= b")
Located {pos = Pos {line = 1, col = 1}, unLoc = TIdent "a"}
Located {pos = Pos {line = 2, col = 3}, unLoc = TBad '@'}
Located {pos = Pos {line = 2, col = 5}, unLoc = TSym "<="}
Located {pos = Pos {line = 2, col = 8}, unLoc = TIdent "b"}
Located {pos = Pos {line = 2, col = 9}, unLoc = TEnd}
```

```
ghci> let src = "x1'<=-3 # done"
ghci> mapM_ print (map unLoc (lexMini src))
TIdent "x1'"
TSym "<="
TSym "-"
TInt 3
TEnd
ghci> let two = "var x = 1;\nx := x + * 2"
ghci> putStrLn (excerpt two (Pos 2 10))
  x := x + * 2
           ^
```

## What the checks test

- **advance**: a newline moves to the next line, column 1; a tab or any other character moves one column. A failure usually means the newline case is missing or resets to column 0.
- **positions**: the length is the input's plus one; `positions "ab\nc"` is 1:1 1:2 1:3 2:1 2:2; the empty input. A failure usually means `map` was used instead of `scanl`, or the start value was dropped.
- **stripComments exact**: the examples above, a comment at end of input, `#` at column 1, two `#` on one line, text without comments unchanged. A failure usually means `lines`/`unlines` (which adds a final newline), or the newline was deleted along with the comment.
- **integers**: values, leading zeros, a 30-digit number, `12abc`. A failure usually means `read` on the wrong span, or `Int` overflow.
- **names and keywords**: `x1'`, `_tmp`, every keyword, `letter`, `iffy`, `in`. A failure usually means keywords were matched as prefixes instead of reading the whole name first.
- **symbols**: each symbol alone; `<=` versus `<`, `!=`, `:=`, `->`, `\`; `x--1`; `a<=-3`. A failure usually means the symbols were tried in the wrong order, or one character at a time.
- **bad characters**: `@`, `$` and a lone `!` become `TBad` at the right position, and lexing continues. A failure usually means an `error` call, or the bad character was swallowed.
- **positions of tokens**: every token's line and column in multi-line input with comments. A failure usually means comments were stripped after pairing, or positions were taken from the original text.
- **end token**: exactly one `TEnd`, last, at the end position, for empty, blank and normal input. A failure usually means `TEnd` is missing, duplicated, or placed at the last token.
- **streams endless input**: `take 3 (lexMini (cycle "x "))` returns within the timeout. A failure usually means something needs the whole input first: `length`, `reverse`, an eager `last`, or a line splitter that searches for `\n` before yielding.
- **excerpt**: exact text for a middle line, column 1, and a line past the end. A failure usually means an extra trailing newline, or the caret is off by one.

A test program that doesn't compile against your code reports one line, `✗ tests/Stage01.hs builds`, followed by GHC's errors.

This is the first stage, so only its own checks run. From stage 2 on, every earlier stage's checks run too.

## Run it by hand

From the project root:

```
cd ~/learn/workspace/haskell-lang
cabal repl
```

Then in ghci (`:r` reloads after you edit):

```
ghci> lexMini "let x = 1 in x"
ghci> map unLoc (lexMini "a<=-3")
ghci> :r
```

The same checks `learn` runs, through cabal:

```
cabal test stage01 \
  --test-show-details=direct
```

Or with plain GHC, the way `learn check` builds them. Everything it builds goes under `build/`:

```
ghc --make -XGHC2024 -isrc -itests \
  -outputdir build/obj -main-is Stage01 \
  -o build/bin/Stage01 tests/Stage01.hs
build/bin/Stage01
```

ghci works from any source directory. Small `.ghci` files set the search path, so `ghci Lexer.hs` inside `src/Mini/` finds its imports. In nvim, `<leader>ro` → "ghci: load current file" does the same; the menu also has `cabal build` and `cabal test`.

A comment like `-- >>> positions "ab\nc"` above a function becomes a code lens: `<leader>cl` runs it and writes the result into the file.

## When it goes wrong

- **A type error you don't understand**: `]d` jumps to it, `K` on any name shows its type, and `<leader>q` lists every diagnostic. Most errors in this stage are one argument too many or too few, so compare the type `K` shows with the one you meant.
- **Columns off by one after a newline**: check `advance`'s newline case. Remember that `positions` has one more element than the text; `zip` drops it, which is what you want.
- **stripComments passes but positions are wrong**: strip first, then compute positions on the stripped text. Only line tails are removed, so the remaining columns don't move.
- **The streaming check times out**: something forces the whole input. The usual cause is a comment stripper that looks for the next `\n` before emitting the current character. `foldr` with a step that only conses or drops never does that. In ghci, `take 3 (lexMini (cycle "x "))` then never returns; `Ctrl-C` stops it.
- **`<<loop>>` or a hang in a helper**: a `where` binding defined in terms of itself. Compiled code reports `<<loop>>`; ghci just hangs.
- **Stepping through code**: there's no nvim debugger for Haskell in this setup. Use ghci's: `:break tokenize`, then `:step` and `:show bindings`. Or wrap an expression in `Debug.Trace.trace` for a moment.

## Go deeper

*Learn You a Haskell* covers this stage in one chapter. The sections to read are "Curried functions", "Maps and filters", "Only folds and horses" (including why `foldr` works on infinite lists while `foldl` doesn't), "Function application with $" and "Function composition":

```
~/learn/docs/haskell/lyah/source_md/
  higher-order-functions.md
  syntax-in-functions.md
```

`syntax-in-functions.md` covers guards and `where`. Open both with `learn docs haskell` or `<leader>lD`.

The base reference: `Data-List.html` has `scanl`, `span`, `isPrefixOf` and `unfoldr`. In ghci, `:doc foldr` prints the same docs offline.

```
~/learn/docs/haskell/base-4.22.0.0-docs/
  Prelude.html
  Data-List.html
  Data-Char.html
```

Real lexers to read. Once `learn/fetch.sh` has fetched them, each repository lives under:

```
~/learn/projects/haskell/<name>/
```

- **bsc**, the Bluespec SystemVerilog compiler. It declares `data Token = Token Position LexItem` and `lexStart :: … -> String -> [Token]`, the same shape as `lexMini`. Look at how it tracks line and column as it recurses.

  ```
  src/comp/Lex.hs
  ```

- **purescript**: `lex :: Text -> [LexResult]`, a hand-written lexer for a whole Haskell-like language.

  ```
  src/Language/PureScript/CST/Lexer.hs
  ```

- **elm-compiler**: lexing numbers and names character by character, with keyword checks.

  ```
  compiler/src/Parse/Number.hs
  compiler/src/Parse/Variable.hs
  ```

- **ghc**: the opposite approach, a lexer generated by Alex from regular-expression rules. Compare one rule there with one of your guards.

  ```
  compiler/GHC/Parser/Lexer.x
  ```

- **hadolint**: every Dockerfile lint rule is a fold, the same idea as `foldr` here, packaged so many rules run in one pass:

  ```haskell
  type Rule args =
    Foldl.Fold (InstructionPos args) Failures
  ```

  ```
  src/Hadolint/Rule.hs
  ```

Stretch goals (unchecked):

1. Rewrite `tokenize` with `Data.List.unfoldr`, the dual of `foldr`: it builds a list from a seed. Use the remaining input as the seed, and emit `TEnd` exactly once.
2. Add string literals (`"a\tb"`) as a new token with escapes. Make an unterminated string one bad token at the opening quote, so the error points where the string began.
3. Make tabs advance to the next multiple of 8. Which checks would change, and which functions would you touch? Only `advance`: that's the payoff of the pipeline.
