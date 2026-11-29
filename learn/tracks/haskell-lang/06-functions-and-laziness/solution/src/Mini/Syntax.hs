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
  | Lam String Expr
  | App Expr Expr
  | LetRec String String Expr Expr
  deriving (Eq, Show)

data Value
  = VInt Integer
  | VBool Bool
  | VClosure Env String Expr

-- A recursive closure's environment contains the closure itself, so derived
-- instances would never finish; closures are never equal and show as a tag.
instance Eq Value where
  VInt a == VInt b = a == b
  VBool a == VBool b = a == b
  _ == _ = False

instance Show Value where
  showsPrec d (VInt n) =
    showParen (d > 10) (showString "VInt " . showsPrec 11 n)
  showsPrec d (VBool b) =
    showParen (d > 10) (showString "VBool " . showsPrec 11 b)
  showsPrec _ VClosure {} = showString "<closure>"

data Type = IntType | BoolType | FunType
  deriving (Eq, Show)

typeOf :: Value -> Type
typeOf VInt {} = IntType
typeOf VBool {} = BoolType
typeOf VClosure {} = FunType

data EvalError
  = UnboundVariable String
  | TypeMismatch {expectedType :: Type, actualValue :: Value}
  | DivideByZero
  | NotDeclared String
  | OutOfFuel Int
  | NotAFunction Value
  deriving (Eq, Show)

type Env = Map String Value

data Stmt
  = VarDecl String Expr
  | Assign String Expr
  | Print Expr
  | While Expr [Located Stmt]
  | ExprStmt Expr
  | Def String [String] Expr
  deriving (Eq, Show)
