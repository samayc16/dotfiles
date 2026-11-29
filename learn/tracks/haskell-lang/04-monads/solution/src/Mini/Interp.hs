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

data Store = Store {vars :: Env, outputRev :: [String]}

emptyStore :: Store
emptyStore = Store Map.empty []

printed :: Store -> [String]
printed = reverse . outputRev

lookupVar :: String -> Store -> Maybe Value
lookupVar x = Map.lookup x . vars

-- A State computation whose result may be an error: an error stops the run
-- but keeps the store reached so far.
newtype Interp a = Interp
  {unInterp :: S.State Store (Either (Located EvalError) a)}

instance Functor Interp where
  fmap f m = m >>= pure . f

instance Applicative Interp where
  pure = Interp . pure . Right
  mf <*> ma = do
    f <- mf
    f <$> ma

instance Monad Interp where
  Interp m >>= k = Interp $ do
    r <- m
    case r of
      Left e -> pure (Left e)
      Right a -> unInterp (k a)

liftState :: S.State Store a -> Interp a
liftState = Interp . fmap Right

failAt :: Pos -> EvalError -> Interp a
failAt p = Interp . pure . Left . Located p

exec :: Located Stmt -> Interp ()
exec (Located p s) = case s of
  VarDecl x e -> evalAt p e >>= setVar x
  Assign x e -> do
    known <- liftState (S.gets (Map.member x . vars))
    if known then evalAt p e >>= setVar x else failAt p (NotDeclared x)
  Print e -> evalAt p e >>= emit . pretty
  ExprStmt e -> () <$ evalAt p e
  While c body -> loop
    where
      loop = do
        v <- evalAt p c
        case v of
          VBool True -> mapM_ exec body >> loop
          VBool False -> pure ()
          other -> failAt p (TypeMismatch BoolType other)

evalAt :: Pos -> Expr -> Interp Value
evalAt p e = do
  env <- liftState (S.gets vars)
  either (failAt p) pure (eval env e)

setVar :: String -> Value -> Interp ()
setVar x v =
  liftState (S.modify (\st -> st {vars = Map.insert x v (vars st)}))

emit :: String -> Interp ()
emit l = liftState (S.modify (\st -> st {outputRev = l : outputRev st}))

runProgram
  :: Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)
runProgram st prog = S.runState (unInterp (mapM_ exec prog)) st
