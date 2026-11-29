-- | Stage 2 · the evaluator. README · "Your task" has the rules.
module Mini.Eval (eval) where

import Data.Map.Strict qualified as Map
import Mini.Syntax

eval :: Env -> Expr -> Either EvalError Value
eval env expr = undefined
