-- | Stage 2 · the pretty-printer. Keep the class as it is; write the rest.
module Mini.Pretty (Pretty (..), opSymbol, opLevel) where

import Mini.Syntax

class Pretty a where
  pretty :: a -> String
  pretty = prettyPrec 0
  prettyPrec :: Int -> a -> String
  prettyPrec _ = pretty
  {-# MINIMAL pretty | prettyPrec #-}

opSymbol :: BinOp -> String
opSymbol op = undefined

-- | || 1, && 2, comparisons 3, + - 4, * / % 5
opLevel :: BinOp -> Int
opLevel op = undefined

instance Pretty Expr where
  prettyPrec p expr = undefined

instance Pretty Value where
  pretty v = undefined

instance Pretty Type where
  pretty t = undefined

instance Pretty EvalError where
  pretty err = undefined
