-- | Tokens and source positions. Provided by the track: read it, don't edit it.
module Mini.Token
  ( Pos (..), Located (..), Token (..), keywords, symbols, describe, showPos
  ) where

-- | Line and column, both counted from 1. A tab is one column.
data Pos = Pos { line :: Int, col :: Int }
  deriving (Eq, Ord, Show)

-- | Anything paired with the position where it starts in the source.
data Located a = Located { pos :: Pos, unLoc :: a }
  deriving (Eq, Show)

data Token
  = TInt Integer        -- ^ 42 (never negative: "-" is its own token)
  | TIdent String       -- ^ x, count_2, x'
  | TKeyword String     -- ^ one of 'keywords'
  | TSym String         -- ^ one of 'symbols'
  | TBad Char           -- ^ a character the language doesn't use; the parser reports it
  | TEnd                -- ^ end of input; always the last token
  deriving (Eq, Show)

keywords :: [String]
keywords =
  [ "let", "rec", "in", "if", "then", "else", "true", "false", "not"
  , "var", "print", "while", "def"
  ]

-- | Longest first, so that "<=" is tried before "<".
symbols :: [String]
symbols =
  [ "==", "!=", "<=", ">=", "&&", "||", ":=", "->"
  , "+", "-", "*", "/", "%", "<", ">", "=", "(", ")", "{", "}", ";", "\\"
  ]

-- | How a token is named in an error message.
describe :: Token -> String
describe t = case t of
  TInt n -> quote (show n)
  TIdent x -> quote x
  TKeyword k -> quote k
  TSym s -> quote s
  TBad c -> quote [c]
  TEnd -> "end of input"
  where
    quote s = "'" ++ s ++ "'"

showPos :: Pos -> String
showPos (Pos l c) = show l ++ ":" ++ show c
