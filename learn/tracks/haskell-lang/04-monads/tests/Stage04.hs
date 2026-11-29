-- | Stage 4 checks: the parser monad, statements and the interpreter.
-- They reach Interp only through runProgram, which keeps working in stage 5.
module Stage04 (main) where

import Data.Map.Strict qualified as Map
import Harness
import Mini.Interp
import Mini.Lexer (lexMini)
import Mini.Parser
import Mini.Parser.Core
import Mini.Syntax
import Mini.Token

result :: Reply a -> Either ParseError (a, Int)
result (Ok a rest _) = Right (a, length rest)
result (Err e) = Left e

on :: Parser a -> String -> Either ParseError (a, Int)
on p = result . runParser p . lexMini

stmts :: String -> Either ParseError [Stmt]
stmts = fmap (map unLoc) . parseProgram

int :: Integer -> Expr
int = IntE

v :: String -> Expr
v = Var

-- Run a source program from an empty store.
run :: String -> Either String (Either (Located EvalError) (), [String], [(String, Value)])
run src = case parseProgram src of
  Left e -> Left (renderError e)
  Right prog ->
    let (r, st) = runProgram emptyStore prog
     in Right (r, printed st, Map.toList (vars st))

failsAt :: String -> Int -> Int -> String -> String -> Assertion
failsAt src l c tok label =
  satisfies
    ("parseProgram " ++ show src ++ " fails at " ++ show l ++ ":" ++ show c
      ++ ", found " ++ tok ++ ", expecting " ++ label)
    ok
    (parseProgram src)
  where
    ok (Left (Mismatch p ex f)) = p == Pos l c && f == tok && label `elem` ex
    ok _ = False

main :: IO ()
main =
  runStage
    "stage 4 · monads"
    [ check
        "Parser Monad"
        [ expect "identifier >>= \\x -> integer >>= …"
            (Right (("x", 3), 1))
            (on (identifier >>= \x -> integer >>= \n -> pure (x, n)) "x 3")
        , expect "the next parser can depend on the result"
            (Right (3, 1))
            (on (integer >>= \n -> if n > 0 then pure n else empty) "3")
        , expect "getPos consumes nothing"
            (Right (Pos 1 3, 1))
            (on (identifier *> getPos <* integer) "a 7")
        , expect "failAt fails with Custom"
            (Left (Custom (Pos 1 1) "nope"))
            (parse (identifier *> (failAt (Pos 1 1) "nope" :: Parser ())) (lexMini "a"))
        , expect "a failAt error wins over a further hint"
            (Left (Custom (Pos 1 1) "nope"))
            (parse (many identifier *> (failAt (Pos 1 1) "nope" :: Parser ())) (lexMini "a b 1"))
        , expect "do keeps the left side's hint"
            (Left (Mismatch (Pos 1 7) ["identifier"] "'1'"))
            (parse (do { xs <- many (sym "+" *> identifier); pure xs }) (lexMini "+ a + 1"))
        ]
    , check
        "statement grammar"
        [ expect "var, assign, print"
            (Right [VarDecl "x" (int 1), Assign "x" (Binary Add (v "x") (int 1)), Print (v "x")])
            (stmts "var x = 1; x := x + 1; print x")
        , expect "a trailing ;" (Right [VarDecl "x" (int 1)]) (stmts "var x = 1;")
        , expect "an empty program" (Right []) (stmts "")
        , expect "an expression statement" (Right [ExprStmt (Binary Mul (v "x") (int 2))]) (stmts "x * 2")
        , expect "no ; needed after }"
            (Right [ While (Binary Lt (v "i") (int 3))
                       [Located (Pos 1 15) (Assign "i" (Binary Add (v "i") (int 1)))]
                   , Print (v "i") ])
            (stmts "while i < 3 { i := i + 1 } print i")
        , expect "a ; after } is fine too"
            (Right [While (BoolE False) [], Print (int 1)])
            (stmts "while false { }; print 1")
        , expect "nested loops and positions"
            (Right [ Located (Pos 1 1) (While (v "a")
                       [ Located (Pos 2 3) (While (v "b") [Located (Pos 3 5) (Print (int 1))])
                       , Located (Pos 5 3) (Assign "a" (BoolE False)) ]) ])
            (parseProgram "while a {\n  while b {\n    print 1\n  }\n  a := false\n}")
        , expect "statements are located at their first token"
            (Right [Pos 1 1, Pos 2 3])
            (map pos <$> parseProgram "var x = 1;\n  print x")
        ]
    , check
        "assignment target"
        [ expect "1 + 2 := 3"
            (Left (Custom (Pos 1 1) "only a variable can be assigned to"))
            (parseProgram "1 + 2 := 3")
        , expect "x := 1" (Right [Assign "x" (int 1)]) (stmts "x := 1")
        , expect "in a later statement"
            (Left (Custom (Pos 1 9) "only a variable can be assigned to"))
            (parseProgram "x := 1; x + 1 := 2")
        ]
    , check
        "statement errors"
        [ failsAt "print 1 print 2" 1 9 "'print'" "';'"
        , failsAt "while x { y := 1 " 1 18 "end of input" "'}'"
        , failsAt "var = 3" 1 5 "'='" "identifier"
        , failsAt "print 1; ;" 1 10 "';'" "statement"
        ]
    , check
        "execution"
        [ expect "a loop"
            (Right (Right (), ["32", "5"], [("acc", VInt 32), ("i", VInt 5)]))
            (run "var i = 0; var acc = 1;\nwhile i < 5 { i := i + 1; acc := acc * 2 }\nprint acc; print i")
        , expect "printed lines are oldest first"
            (Right (Right (), ["1", "2", "true"], []))
            (run "print 1; print 1 + 1; print 1 < 2")
        , expect "var redeclares"
            (Right (Right (), ["2"], [("x", VInt 2)]))
            (run "var x = 1; var x = x + 1; print x")
        , expect "an expression statement prints nothing"
            (Right (Right (), [], [("x", VInt 1)]))
            (run "var x = 1; x + 1")
        , expect "a loop that never runs"
            (Right (Right (), [], []))
            (run "while false { print 1 }")
        ]
    , check
        "errors keep the store"
        [ expect "assignment before declaration"
            (Right (Left (Located (Pos 1 21) (NotDeclared "y")), ["1"], [("x", VInt 1)]))
            (run "var x = 1; print x; y := 2; print 99")
        , expect "a runtime error on line 2"
            (Right (Left (Located (Pos 2 1) DivideByZero), [], [("x", VInt 1)]))
            (run "var x = 1;\nprint x / 0")
        , expect "inside a loop: the inner statement"
            (Right (Left (Located (Pos 4 3) (UnboundVariable "z")), ["3"], [("n", VInt 3)]))
            (run "var n = 3;\nwhile n > 0 {\n  print n;\n  n := n - z\n}")
        , expect "a condition that isn't a bool: the while"
            (Right (Left (Located (Pos 1 1) (TypeMismatch BoolType (VInt 1))), [], []))
            (run "while 1 { print 2 }")
        , expect "runProgram continues from a given store"
            (Just (VInt 5))
            (case parseProgram "x := x + 4" of
               Right p -> lookupVar "x" (snd (runProgram (start "var x = 1") p))
               Left _ -> Nothing)
        ]
    ]
  where
    start src = case parseProgram src of
      Right p -> snd (runProgram emptyStore p)
      Left _ -> emptyStore
