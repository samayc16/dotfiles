-- | Stage 2 checks: the syntax tree, the evaluator and the printer.
module Stage02 (main) where

import Data.List (nub)
import Data.Map.Strict qualified as Map
import Harness
import Mini.Eval
import Mini.Pretty
import Mini.Syntax

int :: Integer -> Expr
int = IntE

bin :: BinOp -> Expr -> Expr -> Expr
bin = Binary

ev :: Expr -> Either EvalError Value
ev = eval (Map.fromList [("y", VInt 7), ("t", VBool True)])

evals :: String -> Expr -> Either EvalError Value -> Assertion
evals what e want = expect what want (ev e)

prints :: Expr -> String -> Assertion
prints e want = expect (show e) want (pretty e)

boom :: Expr
boom = bin Div (int 1) (int 0)

data OnlyPretty = OnlyPretty

instance Pretty OnlyPretty where
  pretty _ = "p"

data OnlyPrec = OnlyPrec

instance Pretty OnlyPrec where
  prettyPrec n _ = "level " ++ show n

main :: IO ()
main =
  runStage
    "stage 2 · data"
    [ check
        "typeOf and deriving"
        [ expect "typeOf (VInt 1)" IntType (typeOf (VInt 1))
        , expect "typeOf (VBool True)" BoolType (typeOf (VBool True))
        , expect "[minBound .. maxBound :: UnOp]" [Neg, Not] [minBound .. maxBound]
        , expect "13 operators" 13 (length [minBound .. maxBound :: BinOp])
        , expect
            "opSymbol gives 13 different strings"
            13
            (length (nub (map opSymbol [minBound .. maxBound])))
        , expect
            "opLevel"
            [4, 4, 5, 5, 5, 3, 3, 3, 3, 3, 3, 2, 1]
            (map opLevel [minBound .. maxBound])
        ]
    , check
        "arithmetic"
        [ evals "(1 + 2) * 3" (bin Mul (bin Add (int 1) (int 2)) (int 3)) (Right (VInt 9))
        , evals "10 - 4 - 3" (bin Sub (bin Sub (int 10) (int 4)) (int 3)) (Right (VInt 3))
        , evals "-7 / 2" (bin Div (Unary Neg (int 7)) (int 2)) (Right (VInt (-3)))
        , evals "-7 % 2" (bin Mod (Unary Neg (int 7)) (int 2)) (Right (VInt (-1)))
        , evals "7 % -2" (bin Mod (int 7) (Unary Neg (int 2))) (Right (VInt 1))
        , evals
            "2^64 * 2^64"
            (bin Mul (int (2 ^ (64 :: Int))) (int (2 ^ (64 :: Int))))
            (Right (VInt (2 ^ (128 :: Int))))
        , evals "1 / 0" boom (Left DivideByZero)
        , evals "1 % 0" (bin Mod (int 1) (int 0)) (Left DivideByZero)
        , evals "--y" (Unary Neg (Unary Neg (Var "y"))) (Right (VInt 7))
        ]
    , check
        "comparisons and equality"
        [ evals "1 < 2" (bin Lt (int 1) (int 2)) (Right (VBool True))
        , evals "2 <= 2" (bin Le (int 2) (int 2)) (Right (VBool True))
        , evals "1 > 2" (bin Gt (int 1) (int 2)) (Right (VBool False))
        , evals "1 >= 2" (bin Ge (int 1) (int 2)) (Right (VBool False))
        , evals "3 == 3" (bin Eq (int 3) (int 3)) (Right (VBool True))
        , evals "3 != 3" (bin Ne (int 3) (int 3)) (Right (VBool False))
        , evals "t == true" (bin Eq (Var "t") (BoolE True)) (Right (VBool True))
        , evals "true != false" (bin Ne (BoolE True) (BoolE False)) (Right (VBool True))
        , evals
            "1 == true"
            (bin Eq (int 1) (BoolE True))
            (Left (TypeMismatch IntType (VBool True)))
        , evals
            "true == 1"
            (bin Eq (BoolE True) (int 1))
            (Left (TypeMismatch BoolType (VInt 1)))
        , evals
            "true < 1"
            (bin Lt (BoolE True) (int 1))
            (Left (TypeMismatch IntType (VBool True)))
        ]
    , check
        "short-circuit and laziness"
        [ evals
            "false && 1 / 0 == 1"
            (bin And (BoolE False) (bin Eq boom (int 1)))
            (Right (VBool False))
        , evals
            "true || 1 / 0 == 1"
            (bin Or (BoolE True) (bin Eq boom (int 1)))
            (Right (VBool True))
        , evals "true && false" (bin And (BoolE True) (BoolE False)) (Right (VBool False))
        , evals "false || t" (bin Or (BoolE False) (Var "t")) (Right (VBool True))
        , evals
            "true && 1"
            (bin And (BoolE True) (int 1))
            (Left (TypeMismatch BoolType (VInt 1)))
        , evals
            "1 && true"
            (bin And (int 1) (BoolE True))
            (Left (TypeMismatch BoolType (VInt 1)))
        , evals "if true then 1 else 1 / 0" (If (BoolE True) (int 1) boom) (Right (VInt 1))
        , evals "if false then 1 / 0 else 2" (If (BoolE False) boom (int 2)) (Right (VInt 2))
        ]
    , check
        "errors"
        [ evals "z" (Var "z") (Left (UnboundVariable "z"))
        , evals "z + 1 / 0" (bin Add (Var "z") boom) (Left (UnboundVariable "z"))
        , evals "1 / 0 + z" (bin Add boom (Var "z")) (Left DivideByZero)
        , evals "-true" (Unary Neg (BoolE True)) (Left (TypeMismatch IntType (VBool True)))
        , evals "not 1" (Unary Not (int 1)) (Left (TypeMismatch BoolType (VInt 1)))
        , evals
            "1 + true"
            (bin Add (int 1) (BoolE True))
            (Left (TypeMismatch IntType (VBool True)))
        , evals
            "if 1 then 2 else 3"
            (If (int 1) (int 2) (int 3))
            (Left (TypeMismatch BoolType (VInt 1)))
        ]
    , check
        "let and shadowing"
        [ evals
            "let x = 5 in x + 1"
            (Let "x" (int 5) (bin Add (Var "x") (int 1)))
            (Right (VInt 6))
        , evals
            "let y = 1 in let y = y + 10 in y"
            (Let "y" (int 1) (Let "y" (bin Add (Var "y") (int 10)) (Var "y")))
            (Right (VInt 11))
        , evals
            "(let x = 2 in x) + x fails outside"
            (bin Add (Let "x" (int 2) (Var "x")) (Var "x"))
            (Left (UnboundVariable "x"))
        , evals
            "y + (let y = 1 in y)"
            (bin Add (Var "y") (Let "y" (int 1) (Var "y")))
            (Right (VInt 8))
        ]
    , check
        "printing precedence"
        [ prints (bin Mul (bin Add (int 1) (int 2)) (int 3)) "(1 + 2) * 3"
        , prints (bin Add (int 1) (bin Mul (int 2) (int 3))) "1 + 2 * 3"
        , prints (bin Sub (int 10) (bin Sub (int 4) (int 3))) "10 - (4 - 3)"
        , prints (bin Sub (bin Sub (int 10) (int 4)) (int 3)) "10 - 4 - 3"
        , prints (bin Lt (bin Lt (int 1) (int 2)) (BoolE True)) "(1 < 2) < true"
        , prints (bin Eq (Var "a") (bin Lt (Var "b") (Var "c"))) "a == (b < c)"
        , prints (bin Eq (bin Add (Var "a") (int 1)) (Var "b")) "a + 1 == b"
        , prints
            (bin Or (bin And (Unary Not (Var "a")) (Var "b")) (Var "c"))
            "not a && b || c"
        , prints (bin And (Var "a") (bin Or (Var "b") (Var "c"))) "a && (b || c)"
        , prints (Unary Neg (Unary Neg (Var "y"))) "--y"
        , prints (Unary Neg (bin Add (Var "a") (Var "b"))) "-(a + b)"
        , prints (bin Mul (Unary Neg (int 2)) (Unary Not (Var "b"))) "-2 * not b"
        , prints
            (Let "x" (int 5) (bin Add (Var "x") (If (bin Lt (Var "x") (int 3)) (int 1) (int 2))))
            "let x = 5 in x + (if x < 3 then 1 else 2)"
        , prints (bin Add (Let "x" (int 1) (Var "x")) (int 2)) "(let x = 1 in x) + 2"
        , prints
            (If (Var "c") (bin Add (int 1) (int 2)) (Let "z" (int 0) (Var "z")))
            "if c then 1 + 2 else let z = 0 in z"
        ]
    , check
        "printing values, types and errors"
        [ expect "pretty (VInt 42)" "42" (pretty (VInt 42))
        , expect "pretty (VInt (-3))" "-3" (pretty (VInt (-3)))
        , expect "pretty (VBool True)" "true" (pretty (VBool True))
        , expect "pretty (VBool False)" "false" (pretty (VBool False))
        , expect "pretty IntType" "int" (pretty IntType)
        , expect "pretty BoolType" "bool" (pretty BoolType)
        , expect
            "pretty (UnboundVariable \"x\")"
            "unbound variable 'x'"
            (pretty (UnboundVariable "x"))
        , expect
            "pretty (TypeMismatch IntType (VBool True))"
            "type error: expected int, got true"
            (pretty (TypeMismatch IntType (VBool True)))
        , expect "pretty DivideByZero" "division by zero" (pretty DivideByZero)
        ]
    , check
        "Pretty defaults"
        [ expect "only pretty: prettyPrec 5 uses it" "p" (prettyPrec 5 OnlyPretty)
        , expect "only prettyPrec: pretty is level 0" "level 0" (pretty OnlyPrec)
        ]
    ]
