-- | Stage 4 checks for Mini.State alone, so they run as soon as it compiles.
module Stage04State (main) where

import Harness
import Mini.State

counter :: State Int Int
counter = do
  n <- get
  put (n + 1)
  pure n

bump :: Int -> State Int Int
bump a = fmap (+ a) counter

double :: Int -> State Int Int
double b = pure (b * 2)

main :: IO ()
main =
  runStage
    "stage 4 · State"
    [ check
        "State"
        [ expect "runState get 5" (5, 5) (runState get (5 :: Int))
        , expect "runState (put 7) 5" ((), 7) (runState (put 7) (5 :: Int))
        , expect "runState (modify (* 2)) 5" ((), 10) (runState (modify (* 2)) (5 :: Int))
        , expect "runState (gets show) 5" ("5", 5) (runState (gets show) (5 :: Int))
        , expect "evalState counter 3" 3 (evalState counter 3)
        , expect "execState counter 3" 4 (execState counter 3)
        , expect
            "the new state reaches the next step"
            ([0, 1, 2], 3)
            (runState (sequenceA [counter, counter, counter]) 0)
        , expect
            "fmap changes the result, not the state"
            ("0", 1)
            (runState (fmap show counter) 0)
        , expect
            "traverse with a running total"
            ([2, 6, 12], 6)
            (runState (traverse (\x -> modify (+ x) >> gets (* 2)) [1, 2, 3]) (0 :: Int))
        , expect
            "pure a >>= k is k a"
            (runState (bump 4) 1)
            (runState (pure 4 >>= bump) 1)
        , expect "m >>= pure is m" (runState counter 9) (runState (counter >>= pure) 9)
        , expect
            "associativity"
            (runState (counter >>= (\a -> bump a >>= double)) 1)
            (runState ((counter >>= bump) >>= double) 1)
        ]
    ]
