module Mini.Eval (eval) where

import Data.Map.Strict qualified as Map
import Mini.Syntax

eval :: Env -> Expr -> Either EvalError Value
eval env expr = case expr of
  IntE n -> Right (VInt n)
  BoolE b -> Right (VBool b)
  Var x -> maybe (Left (UnboundVariable x)) Right (Map.lookup x env)
  Unary Neg e -> case eval env e of
    Right (VInt n) -> Right (VInt (negate n))
    Right v -> Left (TypeMismatch IntType v)
    Left err -> Left err
  Unary Not e -> case eval env e of
    Right (VBool b) -> Right (VBool (not b))
    Right v -> Left (TypeMismatch BoolType v)
    Left err -> Left err
  Binary And a b -> case eval env a of
    Right (VBool False) -> Right (VBool False)
    Right (VBool True) -> boolResult (eval env b)
    Right v -> Left (TypeMismatch BoolType v)
    Left err -> Left err
  Binary Or a b -> case eval env a of
    Right (VBool True) -> Right (VBool True)
    Right (VBool False) -> boolResult (eval env b)
    Right v -> Left (TypeMismatch BoolType v)
    Left err -> Left err
  Binary op a b -> case eval env a of
    Left err -> Left err
    Right x -> case eval env b of
      Left err -> Left err
      Right y -> binary op x y
  If c t e -> case eval env c of
    Right (VBool b) -> eval env (if b then t else e)
    Right v -> Left (TypeMismatch BoolType v)
    Left err -> Left err
  Let x e body -> case eval env e of
    Right v -> eval (Map.insert x v env) body
    Left err -> Left err

boolResult :: Either EvalError Value -> Either EvalError Value
boolResult (Right v@(VBool _)) = Right v
boolResult (Right v) = Left (TypeMismatch BoolType v)
boolResult (Left err) = Left err

binary :: BinOp -> Value -> Value -> Either EvalError Value
binary op x y = case (op, x, y) of
  (Add, VInt a, VInt b) -> Right (VInt (a + b))
  (Sub, VInt a, VInt b) -> Right (VInt (a - b))
  (Mul, VInt a, VInt b) -> Right (VInt (a * b))
  (Div, VInt _, VInt 0) -> Left DivideByZero
  (Div, VInt a, VInt b) -> Right (VInt (a `quot` b))
  (Mod, VInt _, VInt 0) -> Left DivideByZero
  (Mod, VInt a, VInt b) -> Right (VInt (a `rem` b))
  (Lt, VInt a, VInt b) -> Right (VBool (a < b))
  (Le, VInt a, VInt b) -> Right (VBool (a <= b))
  (Gt, VInt a, VInt b) -> Right (VBool (a > b))
  (Ge, VInt a, VInt b) -> Right (VBool (a >= b))
  (Eq, _, _) -> VBool <$> same
  (Ne, _, _) -> VBool . not <$> same
  (_, VInt _, _) -> Left (TypeMismatch IntType y)
  _ -> Left (TypeMismatch IntType x)
  where
    same = case (x, y) of
      (VInt a, VInt b) -> Right (a == b)
      (VBool a, VBool b) -> Right (a == b)
      _ -> Left (TypeMismatch (typeOf x) y)
