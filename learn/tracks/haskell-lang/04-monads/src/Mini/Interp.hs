-- | Stage 4 · the interpreter: State whose steps can fail. It needs Stmt and
-- NotDeclared in Mini.Syntax first (README · "Your task").
module Mini.Interp
  ( Interp (..), Store, emptyStore, vars, printed, lookupVar
  , exec, runProgram
  ) where

import Data.Map.Strict qualified as Map
import Mini.Eval (eval)
import Mini.Pretty (pretty)
import Mini.State qualified as S
import Mini.Syntax
import Mini.Token (Located (..), Pos)

-- | Add the fields you need; keep `vars`.
data Store = Store {vars :: Env}

emptyStore :: Store
emptyStore = undefined

-- | Lines printed so far, oldest first.
printed :: Store -> [String]
printed st = undefined

lookupVar :: String -> Store -> Maybe Value
lookupVar x st = undefined

newtype Interp a = Interp
  {unInterp :: S.State Store (Either (Located EvalError) a)}

instance Functor Interp where
  fmap f m = undefined

instance Applicative Interp where
  pure a = undefined
  mf <*> ma = undefined

instance Monad Interp where
  m >>= k = undefined

exec :: Located Stmt -> Interp ()
exec stmt = undefined

runProgram
  :: Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)
runProgram st prog = undefined
