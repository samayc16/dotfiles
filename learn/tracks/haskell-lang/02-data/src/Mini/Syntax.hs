-- | Stage 2 · the syntax tree. This file starts with only its header: type
-- the declarations from README · "Your task" below the import. Until they
-- exist nothing in stage 2 compiles, and the check lists what's missing.
module Mini.Syntax
  ( UnOp (..), BinOp (..), Expr (..), Value (..)
  , Type (..), typeOf, EvalError (..), Env
  ) where

import Data.Map.Strict (Map)
