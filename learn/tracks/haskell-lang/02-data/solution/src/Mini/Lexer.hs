module Mini.Lexer (advance, positions, stripComments, tokenize, lexMini, excerpt) where

import Data.Char (digitToInt, isAlpha, isAlphaNum, isDigit, isSpace)
import Data.List (find, isPrefixOf)
import Mini.Token

advance :: Pos -> Char -> Pos
advance (Pos l _) '\n' = Pos (l + 1) 1
advance (Pos l c) _ = Pos l (c + 1)

positions :: String -> [Pos]
positions = scanl advance (Pos 1 1)

stripComments :: String -> String
stripComments = foldr step ""
  where
    step '#' rest = dropWhile (/= '\n') rest
    step c rest = c : rest

isIdentStart, isIdentChar :: Char -> Bool
isIdentStart c = isAlpha c || c == '_'
isIdentChar c = isAlphaNum c || c == '_' || c == '\''

tokenize :: Pos -> [(Pos, Char)] -> [Located Token]
tokenize end [] = [Located end TEnd]
tokenize end input@((p, c) : rest)
  | isSpace c = tokenize end rest
  | isDigit c = token (TInt (foldl' (\n d -> 10 * n + toInteger (digitToInt d)) 0 (map snd ds))) ds'
  | isIdentStart c = token (word (map snd ws)) ws'
  | Just s <- find (`isPrefixOf` map snd input) symbols = token (TSym s) (drop (length s) input)
  | otherwise = token (TBad c) rest
  where
    (ds, ds') = span (isDigit . snd) input
    (ws, ws') = span (isIdentChar . snd) input
    word w = if w `elem` keywords then TKeyword w else TIdent w
    token t remaining = Located p t : tokenize end remaining

lexMini :: String -> [Located Token]
lexMini src = tokenize (last ps) (zip ps clean)
  where
    clean = stripComments src
    ps = positions clean

excerpt :: String -> Pos -> String
excerpt src (Pos l c) = "  " ++ text ++ "\n  " ++ replicate (c - 1) ' ' ++ "^"
  where
    text = case drop (l - 1) (lines src) of
      (t : _) -> t
      [] -> ""
