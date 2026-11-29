-- | Stage 6 · random Mini expressions and the round-trip property.
module Mini.Check.Expr
  ( genExpr, shrinkExpr, roundTrips, prop_roundTrip
  ) where

import Mini.Check
import Mini.Parser (parseExpr)
import Mini.Pretty (pretty)
import Mini.Syntax

genExpr :: Gen Expr
genExpr = undefined

shrinkExpr :: Expr -> [Expr]
shrinkExpr e = undefined

-- | parseExpr (printer e) == Right e
roundTrips :: (Expr -> String) -> Expr -> Bool
roundTrips printer e = undefined

prop_roundTrip :: Expr -> Bool
prop_roundTrip = undefined
