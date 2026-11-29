-- | Stage 6 checks for the property tester alone (Mini.Check), so they run as
-- soon as it compiles, before the language changes are done.
module Stage06Check (main) where

import Data.List (nub)
import Harness
import Mini.Check
import Mini.Check.Random (mkSeed)

-- Both candidates fail; taking the first ends at 0 in one step, taking the
-- last would need two.
smallerOf :: Int -> [Int]
smallerOf x = [y | y <- [0, 1], y < x]

main :: IO ()
main =
  runStage
    "stage 6 · your QuickCheck"
    [ check
        "deterministic Gen"
        [ expect "take 5 (sample 10 7 (chooseInt (1, 6)))"
            [4, 1, 1, 4, 5] (take 5 (sample 10 7 (chooseInt (1, 6))))
        , expect "the same seed gives the same values"
            (take 20 (sample 10 3 arbitrary :: [Int]))
            (take 20 (sample 10 3 arbitrary))
        , holds "different seeds give different values"
            ((take 20 (sample 10 3 arbitrary) :: [Int]) /= take 20 (sample 10 4 arbitrary))
        , expect "runGen threads the seed"
            (take 2 (sample 10 9 (chooseInt (0, 1000))))
            (let (a, s) = runGen (chooseInt (0, 1000)) 10 (mkSeed 9)
                 (b, _) = runGen (chooseInt (0, 1000)) 10 s
              in [a, b])
        , expect "sample is endless" 1000 (length (take 1000 (sample 1 1 (pure ()))))
        , expect "sized sees the size" [7, 7] (take 2 (sample 7 1 (sized pure)))
        , expect "resize changes it" [3] (take 1 (sample 7 1 (resize 3 (sized pure))))
        ]
    , check
        "combinators"
        [ holds "chooseInt stays in range, either order"
            (all (\x -> x >= 2 && x <= 5) (take 500 (sample 10 1 (chooseInt (5, 2)))))
        , holds "chooseInt hits both ends"
            (let xs = take 500 (sample 10 1 (chooseInt (2, 5))) in 2 `elem` xs && 5 `elem` xs)
        , holds "chooseInteger across a huge range"
            (all (\x -> x >= -(2 ^ (80 :: Int)) && x <= 2 ^ (80 :: Int))
               (take 200 (sample 10 1 (chooseInteger (-(2 ^ (80 :: Int)), 2 ^ (80 :: Int))))))
        , holds "elements picks every element"
            (let xs = take 300 (sample 10 2 (elements "abc")) in all (`elem` xs) "abc")
        , holds "oneof uses every generator"
            (let xs = take 300 (sample 10 2 (oneof [pure 'x', pure 'y'])) in nub xs /= "x" && nub xs /= "y")
        , satisfies "frequency follows its weights (3:1 over 4000)"
            (\n -> n > 2800 && n < 3200)
            (length (filter id (take 4000 (sample 10 5 (frequency [(3, pure True), (1, pure False)])))))
        , holds "listOf lengths stay within the size"
            (all ((<= 4) . length) (take 300 (sample 4 6 (listOf (pure ())))))
        , holds "listOf reaches the size"
            (any ((== 4) . length) (take 300 (sample 4 6 (listOf (pure ())))))
        , expect "vectorOf" [3, 3] (map length (take 2 (sample 9 1 (vectorOf 3 (pure 'z')))))
        , holds "arbitrary Int stays in [-size, size]"
            (all (\x -> abs x <= 6) (take 500 (sample 6 8 (arbitrary :: Gen Int))))
        ]
    , check
        "shrinking functions"
        [ expect "shrinkIntegral 100" [0, 50, 75, 88, 94, 97, 99] (shrinkIntegral (100 :: Int))
        , expect "shrinkIntegral (-100)"
            [100, 0, -50, -75, -88, -94, -97, -99] (shrinkIntegral (-100 :: Integer))
        , expect "shrinkIntegral 1" [0] (shrinkIntegral (1 :: Int))
        , expect "shrinkIntegral 0" [] (shrinkIntegral (0 :: Int))
        , expect "shrinkList shrinkIntegral [1,2,3,4]"
            [ [], [3, 4], [1, 2], [2, 3, 4], [1, 3, 4], [1, 2, 4], [1, 2, 3]
            , [0, 2, 3, 4], [1, 0, 3, 4], [1, 1, 3, 4], [1, 2, 0, 4], [1, 2, 2, 4]
            , [1, 2, 3, 0], [1, 2, 3, 2], [1, 2, 3, 3] ]
            (shrinkList shrinkIntegral [1, 2, 3, 4 :: Int])
        , expect "shrinkList on [3]" [[], [0], [2]] (shrinkList shrinkIntegral [3 :: Int])
        , expect "shrink True" [False] (shrink True)
        ]
    , check
        "runner and shrinking"
        [ expect "n < 10 shrinks to exactly 10"
            (Failed 15 1 "10") (checkWith stdArgs arbitrary shrink (\n -> n < (10 :: Integer)))
        , expect "length xs < 3 shrinks to [0,0,0]"
            (Failed 6 5 "[0,0,0]") (checkWith stdArgs arbitrary shrink (\xs -> length (xs :: [Int]) < 3))
        , expect "a property that holds"
            (Passed 100) (checkWith stdArgs arbitrary shrink (\xs -> reverse (reverse xs) == (xs :: [Int])))
        , expect "numTests is respected"
            (Passed 7) (checkWith stdArgs {numTests = 7} arbitrary shrink (\b -> b || not b))
        , expect "maxShrinks is respected"
            (Failed 15 0 "13") (checkWith stdArgs {maxShrinks = 0} arbitrary shrink (\n -> n < (10 :: Integer)))
        , expect "the first failing candidate is taken"
            (Failed 1 1 "0")
            (checkWith stdArgs {numTests = 1} (pure (5 :: Int)) smallerOf (const False))
        ]
    ]
