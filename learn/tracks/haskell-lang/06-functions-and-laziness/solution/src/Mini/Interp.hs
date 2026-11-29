module Mini.Interp
  ( Interp, Config (..), defaultConfig
  , Store, emptyStore, vars, printed, clearOutput, lookupVar
  , exec, runProgram, runProgramWith
  ) where

import Control.Monad (when)
import Control.Monad.Except (ExceptT, runExceptT, throwError)
import Control.Monad.Reader (ReaderT, asks, runReaderT)
import Control.Monad.State.Strict (State, gets, modify', runState)
import Data.Map.Strict qualified as Map
import Mini.Eval (eval)
import Mini.Pretty (pretty)
import Mini.Syntax
import Mini.Token (Located (..), Pos)

data Config = Config {maxSteps :: Int, echo :: Bool}

defaultConfig :: Config
defaultConfig = Config {maxSteps = 100000, echo = False}

data Store = Store
  { vars :: Env
  , outputRev :: [String]
  , steps :: !Int
  }

emptyStore :: Store
emptyStore = Store Map.empty [] 0

printed :: Store -> [String]
printed = reverse . outputRev

clearOutput :: Store -> Store
clearOutput st = st {outputRev = []}

lookupVar :: String -> Store -> Maybe Value
lookupVar x = Map.lookup x . vars

-- ExceptT over State: an error stops the run but keeps the store reached so far.
type Interp = ReaderT Config (ExceptT (Located EvalError) (State Store))

exec :: Located Stmt -> Interp ()
exec (Located p s) = tick p >> case s of
  VarDecl x e -> evalAt p e >>= setVar x
  Assign x e -> do
    known <- gets (Map.member x . vars)
    if known then evalAt p e >>= setVar x else failAt p (NotDeclared x)
  Print e -> evalAt p e >>= emit . pretty
  ExprStmt e -> do
    v <- evalAt p e
    shouldEcho <- asks echo
    when shouldEcho (emit (pretty v))
  While c body -> loop
    where
      loop = do
        v <- evalAt p c
        case v of
          VBool True -> mapM_ exec body >> tick p >> loop
          VBool False -> pure ()
          other -> failAt p (TypeMismatch BoolType other)
  Def f params body -> do
    env <- gets vars
    case params of
      x : xs -> do
        let closure = VClosure env' x (foldr Lam body xs)
            env' = Map.insert f closure env
        setVar f closure
      [] -> error "Mini.Interp: the parser never builds a def without parameters"

tick :: Pos -> Interp ()
tick p = do
  limit <- asks maxSteps
  n <- gets steps
  when (n >= limit) (failAt p (OutOfFuel limit))
  modify' (\st -> st {steps = n + 1})

evalAt :: Pos -> Expr -> Interp Value
evalAt p e = do
  env <- gets vars
  either (failAt p) pure (eval env e)

failAt :: Pos -> EvalError -> Interp a
failAt p = throwError . Located p

setVar :: String -> Value -> Interp ()
setVar x v = modify' (\st -> st {vars = Map.insert x v (vars st)})

emit :: String -> Interp ()
emit l = modify' (\st -> st {outputRev = l : outputRev st})

runProgramWith
  :: Config -> Store -> [Located Stmt]
  -> (Either (Located EvalError) (), Store)
runProgramWith cfg st prog =
  runState (runExceptT (runReaderT (mapM_ exec prog) cfg)) st {steps = 0}

runProgram
  :: Store -> [Located Stmt] -> (Either (Located EvalError) (), Store)
runProgram = runProgramWith defaultConfig
