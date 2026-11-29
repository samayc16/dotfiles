-- | Stage 6 checks: functions in Mini, laziness, the round trip, the canary.
module Stage06 (main) where

import Data.List (nub)
import Data.Map.Strict qualified as Map
import Harness
import Mini.Check
import Mini.Check.Expr
import Mini.Eval
import Mini.Interp
import Mini.Parser
import Mini.Pretty
import Mini.Syntax
import Mini.Token
import System.Directory (doesFileExist, findExecutable)
import System.Environment (lookupEnv)
import System.Process (readProcessWithExitCode)

value :: String -> Either String Value
value src = case parseExpr src of
  Left e -> Left ("doesn't parse: " ++ show e)
  Right e -> either (Left . pretty) Right (eval Map.empty e)

evaluates :: String -> Either String Value -> Assertion
evaluates src want = expect src want (value src)

prints :: Expr -> String -> Assertion
prints e want = expect (show e) want (pretty e)

v :: String -> Expr
v = Var

-- Node count, then a leaf rank: the order that makes shrinking terminate.
measure :: Expr -> (Int, Int, Integer)
measure e = (nodes e, leafRank e, ints e)
  where
    nodes x = 1 + sum (map nodes (children x))
    leafRank x = case x of
      Var _ -> 3
      BoolE True -> 2
      BoolE False -> 1
      IntE _ -> 1
      _ -> sum (map leafRank (children x))
    ints x = case x of
      IntE n -> n
      _ -> sum (map ints (children x))

children :: Expr -> [Expr]
children e = case e of
  Unary _ a -> [a]
  Binary _ a b -> [a, b]
  If a b c -> [a, b, c]
  Let _ a b -> [a, b]
  Lam _ a -> [a]
  App a b -> [a, b]
  LetRec _ _ a b -> [a, b]
  _ -> []

constructorName :: Expr -> String
constructorName = head . words . show

allSubterms :: Expr -> [Expr]
allSubterms e = e : concatMap allSubterms (children e)

-- A printer that forgets every parenthesis.
sloppy :: Expr -> String
sloppy e = case e of
  Binary o a b -> sloppy a ++ " " ++ opSymbol o ++ " " ++ sloppy b
  Unary Neg a -> "-" ++ sloppy a
  Unary Not a -> "not " ++ sloppy a
  App f a -> sloppy f ++ " " ++ sloppy a
  _ -> pretty e

samples :: [Expr]
samples = take 500 (sample 30 11 genExpr)

main :: IO ()
main =
  runStage
    "stage 6 · functions and laziness"
    [ check
        "closures and scope"
        [ evaluates "let x = 1 in let f = \\y -> x + y in let x = 100 in f 1" (Right (VInt 2))
        , evaluates "let k = \\x -> \\y -> x in k 7 8" (Right (VInt 7))
        , evaluates "(\\x -> x * x) 9" (Right (VInt 81))
        , evaluates "let mk = \\n -> \\m -> n + m in let add5 = mk 5 in add5 1 + add5 2" (Right (VInt 13))
        , expect "a lambda evaluates to a closure" (Right "<function>") (pretty <$> value "\\x -> x")
        ]
    , check
        "currying and application"
        [ evaluates "let add = \\x y -> x + y in let inc = add 1 in inc 41" (Right (VInt 42))
        , evaluates "let twice = \\f x -> f (f x) in twice (\\n -> n * 3) 2" (Right (VInt 18))
        , expect "f x y is (f x) y" (Right (App (App (v "f") (v "x")) (v "y"))) (parseExpr "f x y")
        , expect "\\x y -> b is two lambdas"
            (Right (Lam "x" (Lam "y" (v "b")))) (parseExpr "\\x y -> b")
        , expect "f -1 is f - 1" (Right (Binary Sub (v "f") (IntE 1))) (parseExpr "f -1")
        , expect "-f x is -(f x)" (Right (Unary Neg (App (v "f") (v "x")))) (parseExpr "-f x")
        , expect "let rec f x y = b in e"
            (Right (LetRec "f" "x" (Lam "y" (v "b")) (v "e"))) (parseExpr "let rec f x y = b in e")
        ]
    , check
        "recursion"
        [ evaluates "let rec fact n = if n < 1 then 1 else n * fact (n - 1) in fact 20"
            (Right (VInt 2432902008176640000))
        , evaluates "let rec fib n = if n < 2 then n else fib (n - 1) + fib (n - 2) in fib 15"
            (Right (VInt 610))
        , evaluates "let rec even n = if n == 0 then true else not even (n - 1) in even 10"
            (Right (VBool True))
        , expect "def in a program"
            ["120"]
            (runs "def fact n = if n < 1 then 1 else n * fact (n - 1); print fact 5")
        , expect "def captures the variables at the time"
            ["11", "11"]
            (runs "var k = 10; def addk x = x + k; print addk 1; var k = 0; print addk 1")
        ]
    , check
        "errors"
        [ evaluates "1 2" (Left "cannot call 1: it is not a function")
        , evaluates "(\\x -> x) == (\\x -> x)" (Left "type error: expected int, got <function>")
        , expect "pretty FunType" "function" (pretty FunType)
        , expect "apply on a non-function"
            (Left (NotAFunction (VBool True))) (apply (VBool True) (VInt 1))
        ]
    , check
        "closures terminate"
        [ holds "show of a recursive closure" (length (show recursive) < 40)
        , holds "a closure is not equal to itself" (not (recursive == recursive))
        , expect "pretty of a recursive closure" "<function>" (pretty recursive)
        , expect "show keeps parentheses" "Just (VInt (-3))" (show (Just (VInt (-3))))
        ]
    , check
        "printing and parsing functions"
        [ prints (App (App (v "f") (v "x")) (App (v "g") (v "y"))) "f x (g y)"
        , prints (App (Unary Neg (v "x")) (v "y")) "(-x) y"
        , prints (Lam "x" (Binary Add (v "x") (IntE 1))) "\\x -> x + 1"
        , prints (Binary Add (App (v "f") (v "x")) (Lam "y" (v "y"))) "f x + (\\y -> y)"
        , prints (LetRec "f" "x" (App (v "f") (v "x")) (v "f")) "let rec f x = f x in f"
        , prints (App (Lam "x" (v "x")) (IntE 1)) "(\\x -> x) 1"
        , expect "parse (pretty e) for a nested tree"
            (Right nested) (parseExpr (pretty nested))
        ]
    , check
        "generator coverage"
        [ holds "every constructor appears"
            (let seen = nub (map constructorName (concatMap allSubterms samples))
              in all (`elem` seen) ["IntE", "BoolE", "Var", "Unary", "Binary", "If", "Let", "Lam", "App", "LetRec"])
        , holds "every operator appears"
            (let ops = nub [o | Binary o _ _ <- concatMap allSubterms samples]
              in length ops == length [minBound .. maxBound :: BinOp])
        , holds "no negative IntE" (and [n >= 0 | IntE n <- concatMap allSubterms samples])
        , holds "no keyword names"
            (and [x `notElem` keywords | Var x <- concatMap allSubterms samples])
        , holds "some trees are deeper than 3" (any ((> 3) . depth) samples)
        ]
    , check
        "shrinker sanity"
        [ holds "every candidate is smaller"
            (and [measure c < measure e | e <- take 200 samples, c <- shrinkExpr e])
        , expect "IntE 0 has nowhere to go" [] (shrinkExpr (IntE 0))
        , expect "BoolE False has nowhere to go" [] (shrinkExpr (BoolE False))
        ]
    , check
        "round trip"
        ( [ expect ("seed " ++ show s) (Passed 300)
              (checkWith stdArgs {numTests = 300, seed = s} genExpr shrinkExpr prop_roundTrip)
          | s <- [1, 2, 3] ]
            ++ [ expect ("parseExpr (pretty e), e = " ++ show e) (Right e) (parseExpr (pretty e))
               | e <- fixedCorpus ] )
    , check
        "the canary"
        [ satisfies "your checkWith and genExpr catch a printer that drops parentheses"
            caught
            (checkWith stdArgs {numTests = 300} genExpr shrinkExpr (roundTrips sloppy))
        ]
    , checkIO "the REPL" (binaryMatches "tests/fixtures/session06")
    ]
  where
    recursive = either (const (VInt 0)) id (value "let rec f x = f x in f")
    nested = Let "g" (Lam "a" (Lam "b" (App (v "a") (v "b"))))
      (App (App (v "g") (Lam "z" (Unary Not (v "z")))) (BoolE True))
    depth x = 1 + maximum (0 : map depth (children x))
    caught (Failed _ _ cx) = length cx < 100
    caught _ = False
    runs src = case parseProgram src of
      Left e -> ["doesn't parse: " ++ show e]
      Right p -> printed (snd (runProgram emptyStore p))

fixedCorpus :: [Expr]
fixedCorpus =
  [ App (v "f") (IntE 1)
  , App (App (v "f") (v "x")) (v "y")
  , App (v "f") (App (v "g") (v "x"))
  , Lam "x" (App (v "x") (v "x"))
  , App (Lam "x" (v "x")) (Lam "y" (v "y"))
  , Unary Neg (App (v "f") (v "x"))
  , App (Unary Neg (v "f")) (v "x")
  , Binary Add (App (v "f") (IntE 1)) (App (v "g") (IntE 2))
  , LetRec "f" "n" (If (Binary Lt (v "n") (IntE 1)) (IntE 1) (App (v "f") (Binary Sub (v "n") (IntE 1)))) (App (v "f") (IntE 3))
  , Let "k" (Lam "x" (Lam "y" (v "x"))) (App (App (v "k") (IntE 1)) (IntE 2))
  , If (App (v "p") (v "x")) (Lam "a" (v "a")) (Lam "b" (Unary Not (v "b")))
  , App (If (v "c") (v "f") (v "g")) (v "x")
  ]

binaryMatches :: FilePath -> IO [Assertion]
binaryMatches fixture = do
  found <- findMini
  case found of
    Nothing -> pure [holds "the mini binary wasn't built: see the build error above" False]
    Just bin -> do
      input <- readFile (fixture ++ ".in")
      want <- readFile (fixture ++ ".out")
      (_, out, _) <- readProcessWithExitCode bin [] input
      pure [expect ("stdout for " ++ fixture ++ ".in") (lines want) (lines out)]

-- learn's runner builds build/bin/mini and says so in MINI_BIN; under
-- `cabal test` the binary is on PATH instead (build-tool-depends).
findMini :: IO (Maybe FilePath)
findMini = do
  fromEnv <- lookupEnv "MINI_BIN"
  local <- doesFileExist "build/bin/mini"
  case fromEnv of
    Just p -> do
      built <- doesFileExist p
      pure (if built then Just p else Nothing)
    Nothing | local -> pure (Just "build/bin/mini")
    Nothing -> findExecutable "mini"
