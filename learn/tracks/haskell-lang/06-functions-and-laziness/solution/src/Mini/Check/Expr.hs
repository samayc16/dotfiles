module Mini.Check.Expr
  ( genExpr, shrinkExpr, roundTrips, prop_roundTrip
  ) where

import Mini.Check
import Mini.Parser (parseExpr)
import Mini.Pretty (pretty)
import Mini.Syntax

-- None of these is a keyword, and all lex as one identifier.
names :: [String]
names = ["x", "y", "acc", "n'", "f_2"]

genName :: Gen String
genName = elements names

genExpr :: Gen Expr
genExpr = sized go
  where
    leaf =
      oneof
        [ IntE <$> chooseInteger (0, 1000)
        , BoolE <$> arbitrary
        , Var <$> genName
        ]
    go n
      | n <= 1 = leaf
      | otherwise =
          frequency
            [ (2, leaf)
            , (4, Binary <$> elements [minBound .. maxBound] <*> sub <*> sub)
            , (2, Unary <$> elements [minBound .. maxBound] <*> sub)
            , (1, If <$> sub <*> sub <*> sub)
            , (1, Let <$> genName <*> sub <*> sub)
            , (1, Lam <$> genName <*> sub)
            , (2, App <$> sub <*> sub)
            , (1, LetRec <$> genName <*> genName <*> sub <*> sub)
            ]
      where
        sub = go (n `div` 2)

shrinkExpr :: Expr -> [Expr]
shrinkExpr e = case e of
  IntE n -> IntE <$> filter (>= 0) (shrinkIntegral n)
  BoolE True -> [BoolE False]
  BoolE False -> []
  Var _ -> [IntE 0]
  Unary o a -> a : (Unary o <$> shrinkExpr a)
  Binary o a b ->
    [a, b]
      ++ [Binary o a' b | a' <- shrinkExpr a]
      ++ [Binary o a b' | b' <- shrinkExpr b]
  If c t f ->
    [c, t, f]
      ++ [If c' t f | c' <- shrinkExpr c]
      ++ [If c t' f | t' <- shrinkExpr t]
      ++ [If c t f' | f' <- shrinkExpr f]
  Let x a b ->
    [a, b]
      ++ [Let x a' b | a' <- shrinkExpr a]
      ++ [Let x a b' | b' <- shrinkExpr b]
  Lam x b -> b : (Lam x <$> shrinkExpr b)
  App f a ->
    [f, a]
      ++ [App f' a | f' <- shrinkExpr f]
      ++ [App f a' | a' <- shrinkExpr a]
  LetRec f x b body ->
    [b, body]
      ++ [LetRec f x b' body | b' <- shrinkExpr b]
      ++ [LetRec f x b body' | body' <- shrinkExpr body]

roundTrips :: (Expr -> String) -> Expr -> Bool
roundTrips printer e = parseExpr (printer e) == Right e

prop_roundTrip :: Expr -> Bool
prop_roundTrip = roundTrips pretty
