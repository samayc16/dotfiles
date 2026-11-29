module Mini.Syntax
  ( UnOp (..), BinOp (..), Expr (..), Value (..)
  , Type (..), typeOf, EvalError (..), Env, Stmt (..)
  ) where

import Data.Map.Strict (Map)
import Mini.Token (Located)

data UnOp = Neg | Not
  deriving (Eq, Show, Enum, Bounded)

data BinOp
  = Add | Sub | Mul | Div | Mod
  | Eq | Ne | Lt | Le | Gt | Ge
  | And | Or
  deriving (Eq, Show, Enum, Bounded)

data Expr
  = IntE Integer
  | BoolE Bool
  | Var String
  | Unary UnOp Expr
  | Binary BinOp Expr Expr
  | If Expr Expr Expr
  | Let String Expr Expr
  deriving (Eq, Show)

data Value = VInt Integer | VBool Bool
  deriving (Eq, Show)

data Type = IntType | BoolType
  deriving (Eq, Show)

typeOf :: Value -> Type
typeOf VInt {} = IntType
typeOf VBool {} = BoolType

data EvalError
  = UnboundVariable String
  | TypeMismatch {expectedType :: Type, actualValue :: Value}
  | DivideByZero
  | NotDeclared String
  | OutOfFuel Int
  deriving (Eq, Show)

type Env = Map String Value

data Stmt
  = VarDecl String Expr
  | Assign String Expr
  | Print Expr
  | While Expr [Located Stmt]
  | ExprStmt Expr
  deriving (Eq, Show)
