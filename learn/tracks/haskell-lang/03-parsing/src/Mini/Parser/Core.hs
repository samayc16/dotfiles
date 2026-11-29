-- | Stage 3 · parser combinators. The types are given; write the instances
-- and combinators (no Monad instance yet: that's stage 4).
module Mini.Parser.Core
  ( Parser, ParseError (..), Reply (..)
  , runParser, parse, renderError
  , satisfy, sym, keyword, identifier, integer
  , eof, (<?>)
  , sepBy, sepBy1, chainl1, between
  , Alternative (..), optional
  ) where

import Control.Applicative (Alternative (..), optional)
import Data.List (intercalate, nub)
import Mini.Token

data ParseError
  = Mismatch {errPos :: Pos, expected :: [String], found :: String}
  | Custom {errPos :: Pos, reason :: String}
  deriving (Eq, Show)

instance Semigroup ParseError where
  a <> b = undefined

renderError :: ParseError -> String
renderError e = undefined

-- | Result, rest of the input, and the furthest error seen on the way.
data Reply a = Ok a [Located Token] (Maybe ParseError) | Err ParseError

newtype Parser a = Parser {runParser :: [Located Token] -> Reply a}

instance Functor Parser where
  fmap f p = undefined

instance Applicative Parser where
  pure a = undefined
  pf <*> pa = undefined

instance Alternative Parser where
  empty = undefined
  p <|> q = undefined

satisfy :: String -> (Token -> Maybe a) -> Parser a
satisfy label match = undefined

sym :: String -> Parser ()
sym s = undefined

keyword :: String -> Parser ()
keyword k = undefined

identifier :: Parser String
identifier = undefined

integer :: Parser Integer
integer = undefined

eof :: Parser ()
eof = undefined

infix 0 <?>

(<?>) :: Parser a -> String -> Parser a
p <?> label = undefined

sepBy, sepBy1 :: Parser a -> Parser s -> Parser [a]
sepBy p s = undefined
sepBy1 p s = undefined

chainl1 :: Parser a -> Parser (a -> a -> a) -> Parser a
chainl1 p op = undefined

between :: Parser open -> Parser close -> Parser a -> Parser a
between open close p = undefined

parse :: Parser a -> [Located Token] -> Either ParseError a
parse p toks = undefined
