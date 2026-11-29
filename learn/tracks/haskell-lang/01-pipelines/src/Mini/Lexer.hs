-- | Stage 1 · the lexer. Replace every `undefined`; README · "Your task"
-- has the rules. `learn check` (<leader>lc) runs the checks.
module Mini.Lexer
  ( advance, positions, stripComments
  , tokenize, lexMini, excerpt
  ) where

import Data.Char (digitToInt, isAlpha, isAlphaNum, isDigit, isSpace)
import Data.List (find, isPrefixOf)
import Mini.Token

-- | The position of the next character, after this one.
advance :: Pos -> Char -> Pos
advance p c = undefined

-- | Where each character starts, plus the position after the text.
positions :: String -> [Pos]
positions = undefined

-- | Remove each comment: from '#' to the end of its line.
stripComments :: String -> String
stripComments = undefined

-- | Cut positioned characters into tokens; the first argument is where the
-- input ends.
tokenize :: Pos -> [(Pos, Char)] -> [Located Token]
tokenize end input = undefined

lexMini :: String -> [Located Token]
lexMini src = undefined

-- | The source line at a position, and a caret under its column.
excerpt :: String -> Pos -> String
excerpt src p = undefined
