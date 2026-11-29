module Mini.Eval (eval) where

import Data.Map.Strict qualified as Map
import Mini.Syntax

eval :: Env -> Expr -> Either EvalError Value
eval env expr = case expr of
  IntE n -> pure (VInt n)
  BoolE b -> pure (VBool b)
  Var x -> maybe (Left (UnboundVariable x)) pure (Map.lookup x env)
  Unary Neg e -> VInt . negate <$> (eval env e >>= int)
  Unary Not e -> VBool . not <$> (eval env e >>= bool)
  Binary And a b -> do
    x <- eval env a >>= bool
    if x then VBool <$> (eval env b >>= bool) else pure (VBool False)
  Binary Or a b -> do
    x <- eval env a >>= bool
    if x then pure (VBool True) else VBool <$> (eval env b >>= bool)
  Binary op a b -> do
    x <- eval env a
    y <- eval env b
    binary op x y
  If c t e -> do
    b <- eval env c >>= bool
    eval env (if b then t else e)
  Let x e body -> do
    v <- eval env e
    eval (Map.insert x v env) body

int :: Value -> Either EvalError Integer
int (VInt n) = pure n
int v = Left (TypeMismatch IntType v)

bool :: Value -> Either EvalError Bool
bool (VBool b) = pure b
bool v = Left (TypeMismatch BoolType v)

binary :: BinOp -> Value -> Value -> Either EvalError Value
binary op x y = case op of
  Add -> arith (+)
  Sub -> arith (-)
  Mul -> arith (*)
  Div -> divide quot
  Mod -> divide rem
  Lt -> compareWith (<)
  Le -> compareWith (<=)
  Gt -> compareWith (>)
  Ge -> compareWith (>=)
  Eq -> VBool <$> same
  Ne -> VBool . not <$> same
  And -> VBool <$> ((&&) <$> bool x <*> bool y)
  Or -> VBool <$> ((||) <$> bool x <*> bool y)
  where
    arith f = (\a b -> VInt (f a b)) <$> int x <*> int y
    compareWith f = (\a b -> VBool (f a b)) <$> int x <*> int y
    divide f = do
      a <- int x
      b <- int y
      if b == 0 then Left DivideByZero else pure (VInt (f a b))
    same = case x of
      VInt a -> (a ==) <$> int y
      VBool a -> (a ==) <$> bool y
