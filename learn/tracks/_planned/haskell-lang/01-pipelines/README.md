# Stage 1 · Pipelines: a lexer from small functions

At the end of this stage `lexMini` turns Mini source text into a list of tokens, each tagged with
the line and column where it starts. It works even on an input that never ends.

## Where this shows up for real

Every language tool starts by cutting characters into tokens: compilers, linters like ShellCheck
and hadolint, formatters, the SystemVerilog front end in your editor. Their error messages are only
as good as the positions the lexer records. "Unexpected `*` at 12:9" is useful; "syntax error" is
not.

In C you would write one loop with a cursor, a `line` and a `col` counter, and a `switch` on the
current character. Every concern is tangled into that loop: skipping comments, tracking newlines,
deciding between `<` and `<=`, telling `let` from `letter`. Each one is a place for an off-by-one.
In Haskell the same lexer is a **pipeline of small functions over lists**. One function works out
every character's position with `scanl`, one removes comments with `foldr`, one pairs characters
with positions with `zip`, and one cuts the pairs into tokens with `span`. Each piece is a few
lines, has an obvious type, and can be tried on its own in ghci. Because Haskell lists are lazy,
the pipeline streams: each stage produces output as soon as it has read enough input, the way a
Unix pipe does. That is why one of the checks feeds the lexer an endless input and expects the
first three tokens back.

## What you'll learn

- **Currying and partial application:** every Haskell function takes one argument, so `clamp 0 255` is already a useful function, with no wrapper to write.
- **Sections:** `(/= '#')` and `` (`elem` keywords) `` are operators with one side filled in, ready to hand to `filter` or `span`.
- **Composition (`.`, `$`) and point-free style:** a pipeline is written as a chain of functions, so its shape is visible at a glance.
- **`map`, `filter`, `zip`, `zipWith`:** whole-list operations replace index loops and their off-by-ones.
- **`foldr`:** the universal list function: any single pass over a list is a `foldr`, and with a lazy step it works on infinite lists.
- **`foldl'` and `scanl`:** strict accumulation (digits to a number), and an accumulation that keeps every intermediate value (positions).
- **`span` and `break`:** split a list where a predicate stops holding; the core move of any lexer.

## Concepts, worked through

All the snippets in this section form one file, `Pipelines.hs`. `runghc -XGHC2024 Pipelines.hs` prints the
output at the end.

**Every function takes one argument.** `clamp :: Int -> Int -> Int -> Int` reads as
`Int -> (Int -> (Int -> Int))`: give it one `Int` and you get back a function waiting for the next.
Writing `clamp 0 255` is *partial application*. Nothing special happens; you just stop early.

```haskell
import Data.List (isInfixOf)

clamp :: Int -> Int -> Int -> Int
clamp lo hi x = max lo (min hi x)

toByte :: Int -> Int
toByte = clamp 0 255
```

ghci shows the types shrinking one argument at a time:

```
ghci> :t clamp 0
clamp 0 :: Int -> Int -> Int
ghci> :t clamp 0 255
clamp 0 255 :: Int -> Int
```

**Sections** fill in one side of an infix operator: `(/ 2)` halves, `(2 /)` divides 2 by its
argument, and backticks turn a function into an operator so it can be sectioned too. One gotcha:
`(- 1)` is the number minus one, not "subtract one"; write `subtract 1`.

```haskell
isVowel :: Char -> Bool
isVowel = (`elem` "aeiou")
```

**Composition.** `(f . g) x = f (g x)`, so a pipeline reads right to left. `$` is application with
the lowest precedence, so it saves parentheses: `f $ g $ h x` is `f (g (h x))`. Defining a function
without naming its argument (`errorLines = …` instead of `errorLines s = … s`) is called
*point-free*. It reads well for pipelines and badly for anything with more than one use of an
argument; HLS's hlint offers "Eta reduce" as a code action when it applies.

```haskell
errorLines :: String -> [Int]
errorLines = map fst . filter (isInfixOf "ERROR" . snd) . zip [1 ..] . lines
```

`zip [1 ..]` pairs each line with an infinite list of numbers; `zip` stops at the shorter list, so
the infinite one is never a problem. **`zipWith`** combines two lists element by element. Zipping a
list with its own tail gives neighbouring pairs, here the gaps between timestamps:

```haskell
gaps :: [Int] -> [Int]
gaps ts = zipWith (-) (drop 1 ts) ts
```

**`foldr` is the universal list function.** `foldr f z [a, b, c] = f a (f b (f c z))`: it replaces
every `(:)` with `f` and the final `[]` with `z`. `map`, `filter`, `any`, `length` and `concat`
are all `foldr` with a particular `f`. If `f` can return without looking at its second argument,
the rest of the list is never evaluated, so `foldr` can work on an infinite list:

```haskell
mapR :: (a -> b) -> [a] -> [b]
mapR f = foldr (\x acc -> f x : acc) []

filterR :: (a -> Bool) -> [a] -> [a]
filterR p = foldr (\x acc -> if p x then x : acc else acc) []

anyR :: (a -> Bool) -> [a] -> Bool
anyR p = foldr (\x acc -> p x || acc) False
```

`anyR (> 1000) [1 ..]` returns `True`: `||` stops at the first `True`, so the unread tail of
`[1 ..]` is never built. That property is what makes your comment stripper stream.

**`foldl'` and `scanl`.** To build *one* value from a list where every element matters (a sum, or
a number from its digits), use `foldl'` (in the Prelude since GHC 9.10). It is strict in its
accumulator. Plain `foldl` builds a chain of unevaluated `(+)` thunks first and can exhaust memory
on long lists. `scanl` is a fold that returns every intermediate accumulator, starting value
included, so the result is one element longer than the input:

```haskell
keyValue :: String -> (String, String)
keyValue s = let (k, rest) = break (== '=') s in (k, drop 1 rest)

main :: IO ()
main = do
  print (map toByte [-5, 100, 300])
  print (filter isVowel "functional", map (subtract 1) [10, 20], map (`div` 2) [9, 10])
  print (errorLines "ok\nERROR: bus timeout\nwarn\nERROR: x")
  print (gaps [10, 15, 27, 30])
  print (mapR (* 2) [1, 2, 3], filterR even [1 .. 10], anyR (> 1000) [1 ..])
  print (foldl' (+) 0 [1 .. 100], scanl (+) 0 [5, -3, 10])
  print (keyValue "width=32", keyValue "flag")
```

**`span` and `break`.** `span p xs` splits `xs` into the longest prefix whose elements satisfy `p`
and the rest; `break p` is `span (not . p)`. A lexer is mostly `span`: digits while `isDigit`,
name characters while `isIdentChar`. Output of the whole file:

```
[0,100,255]
("uioa",[9,19],[4,5])
[2,4]
[5,12,3]
([2,4,6],[2,4,6,8,10],True)
(5050,[0,5,2,12])
(("width","32"),("flag",""))
```

Two more gotchas. `unlines (lines s)` is not always `s`: `lines` forgets whether the text ended
in a newline, and `unlines` always adds one. And GHC 9.14's `-Wall` warns about `head` and `tail`
(`-Wx-partial`), because they crash on `[]`. Pattern matching or `drop 1` is safer.

| tool | type | use it for |
|---|---|---|
| `(.)`, `($)` | `(b -> c) -> (a -> b) -> a -> c`, `(a -> b) -> a -> b` | pipelines, fewer parentheses |
| `foldr` | `(a -> b -> b) -> b -> [a] -> b` | any single pass; lazy, works on infinite lists |
| `foldl'` | `(b -> a -> b) -> b -> [a] -> b` | strict accumulation into one value |
| `scanl` | `(b -> a -> b) -> b -> [a] -> [b]` | every intermediate accumulator |
| `span`, `break` | `(a -> Bool) -> [a] -> ([a], [a])` | cut a prefix off a list |
| `zip`, `zipWith` | `[a] -> [b] -> [(a, b)]` | walk two lists together; stops at the shorter |

## Your task

Edit **`src/Mini/Lexer.hs`**; the starter has every signature with `undefined` bodies. Read but
don't edit **`src/Mini/Token.hs`**. Don't edit `mini.cabal` or anything in `tests/`; `learn`
replaces those each stage. This is the part of `Token.hs` you need:

```haskell
data Pos = Pos { line :: Int, col :: Int } deriving (Eq, Ord, Show)
data Located a = Located { pos :: Pos, unLoc :: a } deriving (Eq, Show)

data Token
  = TInt Integer | TIdent String | TKeyword String | TSym String
  | TBad Char       -- a character Mini doesn't use; the parser reports it later
  | TEnd            -- always the last token
  deriving (Eq, Show)

keywords :: [String]   -- let rec in if then else true false not var print while def
symbols :: [String]    -- longest first: == != <= >= && || := -> + - * / % < > = ( ) { } ; \
describe :: Token -> String   -- for error messages: "'*'", "'let'", "end of input"
showPos :: Pos -> String       -- "3:14"
```

What you write:

```haskell
module Mini.Lexer (advance, positions, stripComments, tokenize, lexMini, excerpt) where

advance       :: Pos -> Char -> Pos
positions     :: String -> [Pos]
stripComments :: String -> String
tokenize      :: Pos -> [(Pos, Char)] -> [Located Token]   -- first argument: end-of-input position
lexMini       :: String -> [Located Token]
excerpt       :: String -> Pos -> String
```

1. `advance p '\n'` is the start of the next line (column 1). Any other character, a tab included, moves one column right.
2. `positions s` has `length s + 1` elements: element `i` is where character `i` starts, and the last is the position just after the text. `positions "" == [Pos 1 1]`. Write it with `scanl`.
3. `stripComments` deletes every comment (from `#` to the end of its line, not including the newline) and changes nothing else: `stripComments "a # c\nb" == "a \nb"`, `stripComments "# only" == ""`. Because only line tails are removed, every remaining character keeps its position.
4. `tokenize end pairs` skips whitespace (`isSpace`) and, at each other character, produces exactly one token located at that character:
   - a maximal run of digits is a `TInt` (convert with `foldl'`; `"007"` is `TInt 7`; any size, it's an `Integer`). Digits followed by letters are two tokens: `12abc` is `TInt 12`, `TIdent "abc"`.
   - a letter or `_` starts a name; it continues with letters, digits, `_` and `'`. A name equal to a keyword is a `TKeyword`, otherwise a `TIdent`. Read the whole name first: `letter` is one `TIdent`.
   - otherwise the first entry of `symbols` that is a prefix of the remaining text is a `TSym`. The list is ordered longest first, so `<=` beats `<`, `->` beats `-`, and `x--1` is `x`, `-`, `-`, `1`.
   - anything else is `TBad c` for that one character, and lexing continues.
   - when the pairs run out, the result ends with exactly one `Located end TEnd`.
5. `lexMini src` strips comments, pairs each character with its position, and tokenizes, using the last element of `positions` as the end position. Whitespace-only input gives just the end token: `lexMini "  " == [Located (Pos 1 3) TEnd]`.
6. `lexMini` must stream: `take 3 (lexMini (cycle "x "))` returns three `TIdent "x"` tokens. Nothing may need the whole input before producing the first token.
7. `excerpt src (Pos l c)` is two lines joined by `"\n"`, with no trailing newline: two spaces and line `l` of `src`, then two spaces, `c - 1` spaces and `^`. A line number past the end shows an empty line. Stage 5 prints this under every error message.

Example (whitespace skipped, `@` kept as a bad token, the end token one column past `b`):

```
ghci> mapM_ print (lexMini "a\n  @ <= b")
Located {pos = Pos {line = 1, col = 1}, unLoc = TIdent "a"}
Located {pos = Pos {line = 2, col = 3}, unLoc = TBad '@'}
Located {pos = Pos {line = 2, col = 5}, unLoc = TSym "<="}
Located {pos = Pos {line = 2, col = 8}, unLoc = TIdent "b"}
Located {pos = Pos {line = 2, col = 9}, unLoc = TEnd}
ghci> map unLoc (lexMini "let x1' = 10 in x1'<=-3 # done")
[TKeyword "let",TIdent "x1'",TSym "=",TInt 10,TKeyword "in",TIdent "x1'",TSym "<=",TSym "-",TInt 3,TEnd]
ghci> putStrLn (excerpt "var x = 1;\nx := x + * 2" (Pos 2 10))
  x := x + * 2
           ^
```

## What the checks test

| check | verifies | a failure usually means |
|---|---|---|
| advance | newline → next line, column 1; tab and other characters → next column | the newline case is missing or resets to column 0 |
| positions | length is input + 1; `positions "ab\nc"` is 1:1 1:2 1:3 2:1 2:2; empty input | `map` instead of `scanl`, or the start value dropped |
| stripComments exact | the examples above, a comment at end of input, `#` at column 1, two `#` on one line, text without comments unchanged | built with `lines`/`unlines` (adds a final newline), or the newline was deleted with the comment |
| integers | values, leading zeros, a 30-digit number, `12abc` | `read` on the wrong span, or `Int` overflow |
| names and keywords | `x1'`, `_tmp`, every keyword, `letter`, `iffy`, `in` | prefix-matching keywords instead of reading the whole name first |
| symbols | each symbol alone; `<=` vs `<`, `!=`, `:=`, `->`, `\`; `x--1`; `a<=-3` | symbols tried in the wrong order, or one character at a time |
| bad characters | `@`, `$`, a lone `!` become `TBad` at the right position and lexing continues | an `error` call, or the bad character swallowed |
| positions of tokens | multi-line input with comments: every token's line and column | comments stripped after pairing, or positions taken from the original text |
| end token | exactly one `TEnd`, last, at the end position, for empty, blank and normal input | `TEnd` missing, duplicated, or at the last token's position |
| streams endless input | `take 3 (lexMini (cycle "x "))` returns within the timeout | something needs the whole input first: `length`, `reverse`, `last` used eagerly, or a line splitter that searches for `\n` before yielding |
| excerpt | exact text for a middle line, column 1, and a line past the end | an extra trailing newline, or the caret off by one |

This is the first stage, so only its own checks run. From stage 2 on, every earlier stage's checks run too.

## Run it by hand

From the project root, `~/learn/workspace/haskell-lang`:

```
cabal repl                                  # loads every module in mini.cabal
ghci> lexMini "let x = 1 in x"
ghci> map unLoc (lexMini "a<=-3")
ghci> :r                                    # reload after editing
cabal test stage01 --test-show-details=direct   # the same checks learn runs
```

Without cabal: `ghci -XGHC2024 -isrc src/Mini/Lexer.hs`. In nvim, `<leader>ro` lists `cabal build`
and `cabal test`. A comment like `-- >>> positions "ab\nc"` above a function becomes a code lens;
`<leader>cl` runs it and writes the result into the file.

## When it goes wrong

- **A type error you don't understand.** `]d` jumps to it, `K` on any name shows its type, and `<leader>q` lists every diagnostic. Most errors in this stage are one argument too many or too few. Compare the type `K` shows with the one you meant.
- **Columns off by one after a newline.** Check `advance`'s newline case, and remember that `positions` has one more element than the text (`zip` drops it, which is what you want).
- **`stripComments` passes on its own but positions are wrong.** Strip first, then compute positions on the stripped text. Since only line tails are removed, the columns of the remaining characters don't move.
- **The streaming check times out.** Something forces the whole input. The usual cause is a comment stripper that looks for the next `\n` before emitting the current character. `foldr` with a step that only conses or drops never does that. If you want to see it happen, `take 3 (lexMini (cycle "x "))` in ghci never returns; `Ctrl-C` stops it.
- **`<<loop>>` or a hang in a recursive helper.** A `where` binding defined in terms of itself. Compiled code reports `<<loop>>`; ghci just hangs.
- **Stepping through code.** There's no nvim debugger for Haskell in this setup. Use ghci's: `:break tokenize`, then `:step` and `:show bindings`. Or wrap an expression in `Debug.Trace.trace ("rest = " ++ show rest)` temporarily.

## Go deeper

- *Learn You a Haskell*, `~/learn/docs/haskell/lyah/source_md/higher-order-functions.md`: "Curried functions", "Maps and filters", "Only folds and horses" (including "Why `foldr` works on infinite lists while `foldl` doesn't"), "Function application with $" and "Function composition". `syntax-in-functions.md` covers guards and `where`. Open them with `learn docs haskell` or `<leader>lD`.
- The base reference, `~/learn/docs/haskell/base-4.22.0.0-docs/`: `Prelude.html`, `Data-List.html` (`scanl`, `span`, `isPrefixOf`, `unfoldr`), `Data-Char.html`. In ghci, `:doc foldr` prints the same documentation offline.
- Real lexers, read from `~/learn/projects/haskell/<name>` once `learn/fetch.sh` has fetched them:
  - **bsc**, the Bluespec SystemVerilog compiler: `src/comp/Lex.hs` declares `data Token = Token Position LexItem` and `lexStart :: LFlags -> FileName -> String -> [Token]`. It's the same shape as your `lexMini`: a hardware-language lexer that is a function from a String to a list of positioned tokens. Look at how it tracks line and column as it recurses.
  - **purescript**: `src/Language/PureScript/CST/Lexer.hs`, `lex :: Text -> [LexResult]`, a hand-written lexer for a full Haskell-like language.
  - **elm-compiler**: `compiler/src/Parse/Number.hs` and `compiler/src/Parse/Variable.hs` lex numbers and names character by character and check names against keywords.
  - **ghc**: `compiler/GHC/Parser/Lexer.x` is the opposite approach, a lexer generated by Alex from regular-expression rules. Compare one rule there with one of your guards.
  - **hadolint**: `src/Hadolint/Rule.hs` defines `type Rule args = Foldl.Fold (InstructionPos args) Failures`. Every Dockerfile lint rule is a fold, the same idea as `foldr` here, packaged so that many rules run in one pass.
- Stretch goals (unchecked):
  1. Rewrite `tokenize` with `Data.List.unfoldr`, the dual of `foldr`: it builds a list from a seed. Use the remaining input as the seed, and emit `TEnd` exactly once.
  2. Add string literals (`"a\tb"`) as a new token with escapes. Make an unterminated string a single bad token at the opening quote, so the error points where the string began.
  3. Make tabs advance to the next multiple of 8. Which checks would change, and which functions would you touch? (Only `advance`: that's the payoff of the pipeline.)
