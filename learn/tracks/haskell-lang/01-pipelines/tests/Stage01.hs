-- | Stage 1 checks: the lexer. Read-only; edit src/Mini/Lexer.hs instead.
module Stage01 (main) where

import Harness
import Mini.Lexer
import Mini.Token

toks :: String -> [Token]
toks = map unLoc . lexMini

at :: Int -> Int -> Pos
at = Pos

main :: IO ()
main =
  runStage
    "stage 1 · pipelines"
    [ check
        "advance"
        [ expect "advance (Pos 1 1) 'a'" (at 1 2) (advance (at 1 1) 'a')
        , expect "advance (Pos 3 7) '\\n'" (at 4 1) (advance (at 3 7) '\n')
        , expect "advance (Pos 2 4) '\\t'" (at 2 5) (advance (at 2 4) '\t')
        ]
    , check
        "positions"
        [ expect "positions \"\"" [at 1 1] (positions "")
        , expect
            "positions \"ab\\nc\""
            [at 1 1, at 1 2, at 1 3, at 2 1, at 2 2]
            (positions "ab\nc")
        , expect
            "length (positions s) == length s + 1"
            11
            (length (positions "x\n\nyz\tw\n q"))
        , expect
            "positions \"\\n\\n\""
            [at 1 1, at 2 1, at 3 1]
            (positions "\n\n")
        ]
    , check
        "stripComments exact"
        [ expect "stripComments \"a # c\\nb\"" "a \nb" (stripComments "a # c\nb")
        , expect "stripComments \"# only\"" "" (stripComments "# only")
        , expect "a comment at the very end" "x := 1 " (stripComments "x := 1 # set")
        , expect "two # on one line" "x \ny" (stripComments "x # a # b\ny")
        , expect "# at column 1, then more lines" "\nz\n" (stripComments "# top\nz\n")
        , expect "no comments: unchanged" "no comment\n" (stripComments "no comment\n")
        ]
    , check
        "integers"
        [ expect "42" [TInt 42, TEnd] (toks "42")
        , expect "007" [TInt 7, TEnd] (toks "007")
        , expect
            "a 30-digit number"
            [TInt 123456789012345678901234567890, TEnd]
            (toks "123456789012345678901234567890")
        , expect "12abc" [TInt 12, TIdent "abc", TEnd] (toks "12abc")
        ]
    , check
        "names and keywords"
        [ expect "x1'" [TIdent "x1'", TEnd] (toks "x1'")
        , expect "_tmp" [TIdent "_tmp", TEnd] (toks "_tmp")
        , expect
            "every keyword"
            (map TKeyword keywords ++ [TEnd])
            (toks (unwords keywords))
        , expect
            "letter iffy in"
            [TIdent "letter", TIdent "iffy", TKeyword "in", TEnd]
            (toks "letter iffy in")
        ]
    , check
        "symbols"
        [ expect "each symbol alone" (map TSym symbols ++ [TEnd]) (toks (unwords symbols))
        , expect "<= before <" [TSym "<=", TSym "<", TEnd] (toks "<=<")
        , expect
            "f=\\x->x!=y:=z"
            [ TIdent "f", TSym "=", TSym "\\", TIdent "x", TSym "->"
            , TIdent "x", TSym "!=", TIdent "y", TSym ":=", TIdent "z", TEnd ]
            (toks "f=\\x->x!=y:=z")
        , expect
            "x--1"
            [TIdent "x", TSym "-", TSym "-", TInt 1, TEnd]
            (toks "x--1")
        , expect
            "a<=-3"
            [TIdent "a", TSym "<=", TSym "-", TInt 3, TEnd]
            (toks "a<=-3")
        ]
    , check
        "bad characters"
        [ expect
            "a @ b"
            [Located (at 1 1) (TIdent "a"), Located (at 1 3) (TBad '@')
            , Located (at 1 5) (TIdent "b"), Located (at 1 6) TEnd]
            (lexMini "a @ b")
        , expect "$ and a lone !" [TBad '$', TBad '!', TInt 1, TEnd] (toks "$!1")
        ]
    , check
        "positions of tokens"
        [ expect
            "a\\n  @ <= b"
            [ Located (at 1 1) (TIdent "a"), Located (at 2 3) (TBad '@')
            , Located (at 2 5) (TSym "<="), Located (at 2 8) (TIdent "b")
            , Located (at 2 9) TEnd ]
            (lexMini "a\n  @ <= b")
        , expect
            "comments keep columns"
            [ Located (at 1 1) (TKeyword "var"), Located (at 1 5) (TIdent "x")
            , Located (at 2 1) (TIdent "x"), Located (at 2 3) (TSym ":=")
            , Located (at 2 6) (TInt 2), Located (at 3 1) TEnd ]
            (lexMini "var x # one\nx := 2 # two\n")
        ]
    , check
        "end token"
        [ expect "empty input" [Located (at 1 1) TEnd] (lexMini "")
        , expect "blank input" [Located (at 1 3) TEnd] (lexMini "  ")
        , expect "after a newline" [Located (at 2 1) TEnd] (lexMini "\n")
        , expect
            "exactly one TEnd, last"
            1
            (length (filter ((== TEnd) . unLoc) (lexMini "let x = 1 in x")))
        ]
    , check
        "streams endless input"
        [ expect
            "take 3 (lexMini (cycle \"x \"))"
            [TIdent "x", TIdent "x", TIdent "x"]
            (map unLoc (take 3 (lexMini (cycle "x "))))
        , expect
            "with a comment in the cycle"
            [TIdent "x", TIdent "y", TIdent "x"]
            (map unLoc (take 3 (lexMini (cycle "x # c\ny\n"))))
        ]
    , check
        "excerpt"
        [ expect
            "line 2, column 10"
            "  x := x + * 2\n           ^"
            (excerpt "var x = 1;\nx := x + * 2" (at 2 10))
        , expect "column 1" "  abc\n  ^" (excerpt "abc" (at 1 1))
        , expect "a line past the end" "  \n    ^" (excerpt "one\ntwo" (at 5 3))
        ]
    ]
