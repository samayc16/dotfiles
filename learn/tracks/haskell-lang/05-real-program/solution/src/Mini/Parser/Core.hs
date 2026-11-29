module Mini.Parser.Core
  ( Parser, ParseError (..), Reply (..)
  , runParser, parse, renderError
  , satisfy, sym, keyword, identifier, integer
  , eof, (<?>), getPos, failAt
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

-- A Custom error always wins (the leftmost one). Otherwise the error further
-- into the input wins, and at the same position the expectations merge.
instance Semigroup ParseError where
  a@Custom {} <> _ = a
  _ <> b@Custom {} = b
  a <> b = case compare (errPos a) (errPos b) of
    GT -> a
    LT -> b
    EQ -> a {expected = nub (expected a ++ expected b)}

renderError :: ParseError -> String
renderError (Custom p r) = showPos p ++ ": " ++ r
renderError (Mismatch p ex f) =
  showPos p ++ ": expected " ++ list ex ++ ", found " ++ f
  where
    list [] = "nothing"
    list [x] = x
    list xs = intercalate ", " (init xs) ++ " or " ++ last xs

type Input = [Located Token]

-- A success remembers the furthest error met on the way, so that a `many`
-- which stopped early still explains why.
data Reply a = Ok a Input (Maybe ParseError) | Err ParseError

newtype Parser a = Parser {runParser :: Input -> Reply a}

instance Functor Parser where
  fmap f (Parser p) = Parser $ \i -> case p i of
    Ok a rest h -> Ok (f a) rest h
    Err e -> Err e

instance Applicative Parser where
  pure a = Parser $ \i -> Ok a i Nothing
  Parser pf <*> Parser pa = Parser $ \i -> case pf i of
    Err e -> Err e
    Ok f rest h1 -> case pa rest of
      Ok a rest' h2 -> Ok (f a) rest' (h1 <> h2)
      Err e -> Err (maybe e (<> e) h1)

instance Alternative Parser where
  empty = Parser $ \i -> Err (errorAt i [])
  Parser p <|> Parser q = Parser $ \i -> case p i of
    ok@Ok {} -> ok
    Err e1 -> case q i of
      Ok a rest h -> Ok a rest (Just (maybe e1 (e1 <>) h))
      Err e2 -> Err (e1 <> e2)

instance Monad Parser where
  Parser p >>= k = Parser $ \i -> case p i of
    Err e -> Err e
    Ok a rest h1 -> case runParser (k a) rest of
      Ok b rest' h2 -> Ok b rest' (h1 <> h2)
      Err e -> Err (maybe e (<> e) h1)

errorAt :: Input -> [String] -> ParseError
errorAt [] ex = Mismatch (Pos 0 0) ex "end of input"
errorAt (Located p t : _) ex = Mismatch p ex (describe t)

satisfy :: String -> (Token -> Maybe a) -> Parser a
satisfy label match = Parser $ \i -> case i of
  Located _ t : rest | Just a <- match t -> Ok a rest Nothing
  _ -> Err (errorAt i [label])

sym :: String -> Parser ()
sym s = satisfy ("'" ++ s ++ "'") (\t -> if t == TSym s then Just () else Nothing)

keyword :: String -> Parser ()
keyword k =
  satisfy ("'" ++ k ++ "'") (\t -> if t == TKeyword k then Just () else Nothing)

identifier :: Parser String
identifier = satisfy "identifier" $ \t -> case t of
  TIdent x -> Just x
  _ -> Nothing

integer :: Parser Integer
integer = satisfy "integer" $ \t -> case t of
  TInt n -> Just n
  _ -> Nothing

eof :: Parser ()
eof = satisfy "end of input" (\t -> if t == TEnd then Just () else Nothing)

infix 0 <?>

(<?>) :: Parser a -> String -> Parser a
Parser p <?> label = Parser $ \i -> case p i of
  Err e@Mismatch {} | here i e -> Err e {expected = [label]}
  Ok a rest (Just h@Mismatch {})
    | here i h -> Ok a rest (Just h {expected = [label]})
  other -> other
  where
    here (Located start _ : _) e = errPos e == start
    here [] _ = True

getPos :: Parser Pos
getPos = Parser $ \i -> case i of
  Located p _ : _ -> Ok p i Nothing
  [] -> Ok (Pos 0 0) i Nothing

failAt :: Pos -> String -> Parser a
failAt p msg = Parser $ \_ -> Err (Custom p msg)

sepBy, sepBy1 :: Parser a -> Parser s -> Parser [a]
sepBy1 p s = (:) <$> p <*> many (s *> p)
sepBy p s = sepBy1 p s <|> pure []

chainl1 :: Parser a -> Parser (a -> a -> a) -> Parser a
chainl1 p op = foldl (\acc (f, x) -> f acc x) <$> p <*> many ((,) <$> op <*> p)

between :: Parser o -> Parser c -> Parser a -> Parser a
between o c p = o *> p <* c

parse :: Parser a -> [Located Token] -> Either ParseError a
parse p toks = case runParser (p <* eof) toks of
  Ok a _ _ -> Right a
  Err e -> Left e
