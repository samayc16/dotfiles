module Mini.Pretty (Pretty (..), opSymbol, opLevel) where

import Mini.Syntax

class Pretty a where
  pretty :: a -> String
  pretty = prettyPrec 0
  prettyPrec :: Int -> a -> String
  prettyPrec _ = pretty
  {-# MINIMAL pretty | prettyPrec #-}

opSymbol :: BinOp -> String
opSymbol op = case op of
  Add -> "+"
  Sub -> "-"
  Mul -> "*"
  Div -> "/"
  Mod -> "%"
  Eq -> "=="
  Ne -> "!="
  Lt -> "<"
  Le -> "<="
  Gt -> ">"
  Ge -> ">="
  And -> "&&"
  Or -> "||"

opLevel :: BinOp -> Int
opLevel op = case op of
  Or -> 1
  And -> 2
  Add -> 4
  Sub -> 4
  Mul -> 5
  Div -> 5
  Mod -> 5
  _ -> 3

parensIf :: Bool -> String -> String
parensIf True s = "(" ++ s ++ ")"
parensIf False s = s

instance Pretty Expr where
  prettyPrec p expr = case expr of
    IntE n -> show n
    BoolE b -> if b then "true" else "false"
    Var x -> x
    Unary Neg e -> parensIf (p > 6) ("-" ++ prettyPrec 6 e)
    Unary Not e -> parensIf (p > 6) ("not " ++ prettyPrec 6 e)
    Binary op a b ->
      let l = opLevel op
          -- comparisons don't associate, so neither side may hold another
          (lp, rp) = if l == 3 then (4, 4) else (l, l + 1)
       in parensIf (p > l) $
            prettyPrec lp a ++ " " ++ opSymbol op ++ " " ++ prettyPrec rp b
    If c t e ->
      parensIf (p > 0) $
        "if " ++ pretty c ++ " then " ++ pretty t ++ " else " ++ pretty e
    Let x e b ->
      parensIf (p > 0) ("let " ++ x ++ " = " ++ pretty e ++ " in " ++ pretty b)

instance Pretty Value where
  pretty (VInt n) = show n
  pretty (VBool b) = if b then "true" else "false"

instance Pretty Type where
  pretty IntType = "int"
  pretty BoolType = "bool"

instance Pretty EvalError where
  pretty err = case err of
    UnboundVariable x -> "unbound variable '" ++ x ++ "'"
    TypeMismatch t v ->
      "type error: expected " ++ pretty t ++ ", got " ++ pretty v
    DivideByZero -> "division by zero"
    NotDeclared x -> "assignment to undeclared variable '" ++ x ++ "'"
    OutOfFuel n -> "out of fuel after " ++ show n ++ " steps"
