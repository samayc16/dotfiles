-- | Stage 3 checks: the parser, Functor/Applicative/Alternative, errors.
module Stage03 (main) where

import Harness
import Mini.Lexer (lexMini)
import Mini.Parser
import Mini.Parser.Core
import Mini.Pretty (pretty)
import Mini.Syntax
import Mini.Token

-- A reply as a comparable value: the result and how many tokens are left.
result :: Reply a -> Either ParseError (a, Int)
result (Ok a rest _) = Right (a, length rest)
result (Err e) = Left e

hint :: Reply a -> Maybe ParseError
hint (Ok _ _ h) = h
hint (Err _) = Nothing

on :: Parser a -> String -> Either ParseError (a, Int)
on p = result . runParser p . lexMini

miss :: Int -> Int -> [String] -> String -> ParseError
miss l c = Mismatch (Pos l c)

parsesTo :: String -> Expr -> Assertion
parsesTo src e = expect ("parseExpr " ++ show src) (Right e) (parseExpr src)

int :: Integer -> Expr
int = IntE

v :: String -> Expr
v = Var

bin :: BinOp -> Expr -> Expr -> Expr
bin = Binary

-- Position, found token, and one label that must be among the expected ones.
failsAt :: String -> Int -> Int -> String -> String -> Assertion
failsAt src l c tok label =
  satisfies
    ("parseExpr " ++ show src ++ " fails at " ++ show l ++ ":" ++ show c
      ++ ", found " ++ tok ++ ", expecting " ++ label)
    ok
    (parseExpr src)
  where
    ok (Left (Mismatch p ex f)) = p == Pos l c && f == tok && label `elem` ex
    ok _ = False

errA, errB, errC, errD, errE :: ParseError
errA = miss 1 3 ["a"] "'x'"
errB = miss 1 5 ["b"] "'y'"
errC = miss 1 5 ["c", "b"] "'y'"
errD = Custom (Pos 1 1) "d"
errE = Custom (Pos 2 1) "e"

corpus :: [Expr]
corpus =
  [ int 0, int 42, BoolE True, BoolE False, v "x", v "n'"
  , bin Add (int 1) (int 2)
  , bin Sub (bin Sub (int 10) (int 4)) (int 3)
  , bin Sub (int 10) (bin Sub (int 4) (int 3))
  , bin Mul (bin Add (int 1) (int 2)) (int 3)
  , bin Add (int 1) (bin Mul (int 2) (int 3))
  , bin Div (bin Mul (v "a") (v "b")) (v "c")
  , bin Mod (v "a") (bin Mod (v "b") (v "c"))
  , bin Lt (bin Lt (int 1) (int 2)) (BoolE True)
  , bin Eq (v "a") (bin Lt (v "b") (v "c"))
  , bin Ne (bin Add (v "a") (int 1)) (v "b")
  , bin Ge (v "a") (v "b"), bin Le (v "a") (v "b"), bin Gt (v "a") (v "b")
  , bin And (v "a") (bin Or (v "b") (v "c"))
  , bin Or (bin And (v "a") (v "b")) (v "c")
  , bin Or (v "a") (bin Or (v "b") (v "c"))
  , Unary Neg (int 3)
  , Unary Neg (Unary Neg (v "y"))
  , Unary Not (bin And (v "a") (v "b"))
  , bin Mul (Unary Neg (int 2)) (Unary Neg (v "x"))
  , Unary Neg (bin Add (v "a") (v "b"))
  , bin Sub (int 2) (Unary Neg (int 3))
  , If (v "c") (int 1) (int 2)
  , If (v "c") (bin Add (int 1) (int 2)) (Let "z" (int 0) (v "z"))
  , bin Add (int 1) (If (v "c") (int 2) (int 3))
  , Let "x" (int 5) (bin Add (v "x") (int 1))
  , bin Add (Let "x" (int 1) (v "x")) (int 2)
  , Let "x" (Let "y" (int 1) (v "y")) (v "x")
  , If (If (v "a") (v "b") (v "c")) (int 1) (int 2)
  , bin Mul (If (v "a") (int 1) (int 2)) (int 3)
  , Unary Not (If (v "a") (v "b") (v "c"))
  , bin Eq (bin Eq (v "a") (v "b")) (v "c")
  , bin Sub (bin Add (int 1) (int 2)) (bin Mul (int 3) (int 4))
  , Let "x" (int 1) (Let "y" (int 2) (bin Mul (v "x") (v "y")))
  ]

normalised :: [(String, String)]
normalised =
  [ ("1+2*3", "1 + 2 * 3"), ("(1 + 2) * 3", "(1 + 2) * 3")
  , ("((x))", "x"), ("(1 - 2) - 3", "1 - 2 - 3"), ("1 - (2 - 3)", "1 - (2 - 3)")
  , ("a<b", "a < b"), ("(a == b)", "a == b"), ("not(a)", "not a")
  , ("- - x", "--x"), ("-(x)", "-x"), ("(-x) * y", "-x * y")
  , ("a && (b && c)", "a && (b && c)"), ("(a || b) || c", "a || b || c")
  , ("if a then b else c", "if a then b else c")
  , ("1 + (if c then 2 else 3)", "1 + (if c then 2 else 3)")
  , ("let x = 1 in (x)", "let x = 1 in x"), ("(let x = 1 in x) * 2", "(let x = 1 in x) * 2")
  , ("x # comment\n+ 1", "x + 1"), ("007 + 0", "7 + 0"), ("true!=false", "true != false")
  ]

main :: IO ()
main =
  runStage
    "stage 3 · parsing"
    [ check
        "Semigroup"
        [ expect "the further error wins (left)" errB (errA <> errB)
        , expect "the further error wins (right)" errB (errB <> errA)
        , expect
            "same position: expectations merge, left first, no duplicates"
            (miss 1 5 ["b", "c"] "'y'")
            (errB <> errC)
        , expect "Custom wins from the left" errD (errD <> errB)
        , expect "Custom wins from the right" errD (errB <> errD)
        , expect "two Custom: the left one" errD (errD <> errE)
        , holds
            "associativity on every triple"
            (and [ (x <> y) <> z == x <> (y <> z)
                 | let es = [errA, errB, errC, errD, errE]
                 , x <- es, y <- es, z <- es ])
        ]
    , check
        "renderError"
        [ expect "one label" "1:5: expected expression, found '*'"
            (renderError (miss 1 5 ["expression"] "'*'"))
        , expect "two labels" "1:7: expected operator or ')', found end of input"
            (renderError (miss 1 7 ["operator", "')'"] "end of input"))
        , expect "three labels" "2:3: expected a, b or c, found 'x'"
            (renderError (miss 2 3 ["a", "b", "c"] "'x'"))
        , expect "Custom" "1:1: only a variable can be assigned to"
            (renderError (Custom (Pos 1 1) "only a variable can be assigned to"))
        ]
    , check
        "primitives"
        [ expect "identifier on \"abc 1\"" (Right ("abc", 2)) (on identifier "abc 1")
        , expect "identifier on \"1\"" (Left (miss 1 1 ["identifier"] "'1'")) (on identifier "1")
        , expect "integer on \"42\"" (Right (42, 1)) (on integer "42")
        , expect "integer on \"x\"" (Left (miss 1 1 ["integer"] "'x'")) (on integer "x")
        , expect "sym \"+\" on \"+\"" (Right ((), 1)) (on (sym "+") "+")
        , expect "sym \"+\" on \"-\"" (Left (miss 1 1 ["'+'"] "'-'")) (on (sym "+") "-")
        , expect "keyword \"let\" on \"let\"" (Right ((), 1)) (on (keyword "let") "let")
        , expect "keyword \"let\" on \"lets\""
            (Left (miss 1 1 ["'let'"] "'lets'")) (on (keyword "let") "lets")
        , expect "eof on \"\"" (Right ((), 0)) (on eof "")
        , expect "eof on \"x\"" (Left (miss 1 1 ["end of input"] "'x'")) (on eof "x")
        , expect "satisfy on \"4\"" (Right (4, 1)) (on evenInt "4")
        , expect "satisfy on \" 3\"" (Left (miss 1 2 ["even"] "'3'")) (on evenInt " 3")
        ]
    , check
        "Functor and Applicative"
        [ expect "fmap length identifier" (Right (3, 1)) (on (fmap length identifier) "abc")
        , expect "pure consumes nothing" (Right (5 :: Int, 2)) (on (pure 5) "x")
        , expect "(,) <$> identifier <*> integer"
            (Right (("x", 1), 2)) (on ((,) <$> identifier <*> integer) "x 1 y")
        , expect "the right parser runs on the rest"
            (Right (("a", "b"), 1)) (on ((,) <$> identifier <*> identifier) "a b")
        , expect "<* keeps the left result" (Right ("a", 1)) (on (identifier <* sym ";") "a ;")
        , expect "*> keeps the right result" (Right ("b", 1)) (on (sym "(" *> identifier) "( b")
        , expect "<$ replaces the result" (Right ('k', 1)) (on ('k' <$ keyword "in") "in")
        , holds "identity law: fmap id p == p"
            (and [ on (fmap id p) s == on p s
                 | p <- [identifier, ("" <$ sym "+")], s <- ["a", "+", "1", ""] ])
        , expect "a failure in the right parser"
            (Left (miss 1 3 ["integer"] "'y'")) (on ((,) <$> identifier <*> integer) "x y")
        ]
    , check
        "Alternative"
        [ expect "<|> takes the left success" (Right (1 :: Int, 1)) (on plusMinus "+")
        , expect "<|> tries the right on failure" (Right (2, 1)) (on plusMinus "-")
        , expect "<|> backtracks to the original input"
            (Right ("y", 1)) (on (tryX <|> (sym "(" *> identifier)) "( y")
        , expect "both fail: errors merge"
            (Left (miss 1 1 ["'+'", "'-'"] "'*'")) (on plusMinus "*")
        , expect "many" (Right (["a", "b"], 2)) (on (many identifier) "a b 1")
        , expect "many on no match" (Right ([], 2)) (on (many identifier) "1")
        , expect "some on no match" (Left (miss 1 1 ["identifier"] "'1'")) (on (some identifier) "1")
        , expect "optional" (Right (Nothing, 2)) (on (optional integer) "x")
        , expect "empty" (Left (miss 1 1 [] "'x'")) (on (empty :: Parser ()) "x")
        ]
    , check
        "hints"
        [ satisfies "parseExpr \"1 + * 2\" fails at 1:5" (at 1 5) (parseExpr "1 + * 2")
        , expect "many remembers why it stopped"
            (Just (miss 1 7 ["identifier"] "'1'"))
            (hint (runParser (many (sym "+" *> identifier)) (lexMini "+ a + 1")))
        , expect "the hint wins over a nearer error"
            (Left (miss 1 7 ["identifier"] "'1'"))
            (parse (many (sym "+" *> identifier)) (lexMini "+ a + 1"))
        ]
    , check
        "labels"
        [ expect "relabels an error at the start"
            (Left (miss 1 1 ["name"] "'1'")) (parse (identifier <?> "name") (lexMini "1"))
        , expect "leaves deeper errors alone"
            (Left (miss 1 3 ["identifier"] "'1'"))
            (parse ((sym "(" *> identifier) <?> "group") (lexMini "( 1"))
        , expect "success is untouched" (Right "a") (parse (identifier <?> "name") (lexMini "a"))
        ]
    , check
        "combinators"
        [ expect "sepBy: none" (Right ([], 1)) (on semiList "")
        , expect "sepBy: one" (Right (["a"], 1)) (on semiList "a")
        , expect "sepBy: many" (Right (["a", "b", "c"], 1)) (on semiList "a ; b ; c")
        , satisfies "sepBy1: none fails" isLeft (on (identifier `sepBy1` sym ";") "")
        , expect "between" (Right (4, 1)) (on (between (sym "(") (sym ")") integer) "( 4 )")
        , expect "chainl1 associates to the left"
            (Right (bin Sub (bin Sub (int 8) (int 3)) (int 2), 1))
            (on (chainl1 (IntE <$> integer) (Binary Sub <$ sym "-")) "8 - 3 - 2")
        ]
    , check "precedence table" precedence
    , check
        "error positions"
        [ failsAt "1 + * 2" 1 5 "'*'" "expression"
        , failsAt "let x = 1" 1 10 "end of input" "'in'"
        , failsAt "(1 + 2" 1 7 "end of input" "')'"
        , failsAt "1 < 2 < 3" 1 7 "'<'" "end of input"
        , failsAt "a @ b" 1 3 "'@'" "end of input"
        , failsAt "" 1 1 "end of input" "expression"
        , failsAt "let in" 1 5 "'in'" "identifier"
        , failsAt "if x then 1" 1 12 "end of input" "'else'"
        , failsAt "x +\n  (y * )" 2 8 "')'" "expression"
        ]
    , check
        "round trip on a corpus"
        ( [ expect ("parseExpr (pretty e), e = " ++ show e) (Right e) (parseExpr (pretty e))
          | e <- corpus ]
            ++ [ expect ("pretty of parseExpr " ++ show s) (Right want) (pretty <$> parseExpr s)
               | (s, want) <- normalised ] )
    ]
  where
    evenInt = satisfy "even" $ \t -> case t of
      TInt n | even n -> Just n
      _ -> Nothing
    plusMinus = (1 <$ sym "+") <|> (2 <$ sym "-")
    tryX = sym "(" *> identifier <* sym "x"
    semiList = identifier `sepBy` sym ";"
    isLeft = either (const True) (const False)
    at l c (Left e) = errPos e == Pos l c
    at _ _ _ = False

precedence :: [Assertion]
precedence =
  [ parsesTo "1 + 2 * 3" (bin Add (int 1) (bin Mul (int 2) (int 3)))
  , parsesTo "1 * 2 + 3" (bin Add (bin Mul (int 1) (int 2)) (int 3))
  , parsesTo "(1 + 2) * 3" (bin Mul (bin Add (int 1) (int 2)) (int 3))
  , parsesTo "10 - 4 - 3" (bin Sub (bin Sub (int 10) (int 4)) (int 3))
  , parsesTo "8 / 4 / 2" (bin Div (bin Div (int 8) (int 4)) (int 2))
  , parsesTo "7 % 4 * 2" (bin Mul (bin Mod (int 7) (int 4)) (int 2))
  , parsesTo "a || b || c" (bin Or (bin Or (v "a") (v "b")) (v "c"))
  , parsesTo "a && b || c" (bin Or (bin And (v "a") (v "b")) (v "c"))
  , parsesTo "a || b && c" (bin Or (v "a") (bin And (v "b") (v "c")))
  , parsesTo "not a && b || c" (bin Or (bin And (Unary Not (v "a")) (v "b")) (v "c"))
  , parsesTo "a < b && c" (bin And (bin Lt (v "a") (v "b")) (v "c"))
  , parsesTo "a + 1 == b" (bin Eq (bin Add (v "a") (int 1)) (v "b"))
  , parsesTo "a != b" (bin Ne (v "a") (v "b"))
  , parsesTo "a <= b" (bin Le (v "a") (v "b"))
  , parsesTo "a >= b" (bin Ge (v "a") (v "b"))
  , parsesTo "a > b" (bin Gt (v "a") (v "b"))
  , parsesTo "-2 * -x" (bin Mul (Unary Neg (int 2)) (Unary Neg (v "x")))
  , parsesTo "2 - -3" (bin Sub (int 2) (Unary Neg (int 3)))
  , parsesTo "--y" (Unary Neg (Unary Neg (v "y")))
  , parsesTo "-3" (Unary Neg (int 3))
  , parsesTo "if a then 1 else 2 + 3" (If (v "a") (int 1) (bin Add (int 2) (int 3)))
  , parsesTo "let x = 5 in x + 1" (Let "x" (int 5) (bin Add (v "x") (int 1)))
  , parsesTo "let x = 2 in x * (3 + 4)"
      (Let "x" (int 2) (bin Mul (v "x") (bin Add (int 3) (int 4))))
  , parsesTo "1 + (if c then 2 else 3)" (bin Add (int 1) (If (v "c") (int 2) (int 3)))
  , parsesTo "true == not false" (bin Eq (BoolE True) (Unary Not (BoolE False)))
  ]
