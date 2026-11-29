module Mini.Syntax
  ( UnOp (..), BinOp (..), Expr (..), Value (..)
  , Type (..), typeOf, EvalError (..), Env
  ) where

import Data.Map.Strict (Map)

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
  deriving (Eq, Show)

type Env = Map String Value
