module Mini.Check
  ( Gen, runGen, sample
  , chooseInteger, chooseInt, elements, oneof, frequency
  , sized, resize, listOf, vectorOf
  , Arbitrary (..), shrinkIntegral, shrinkList
  , Args (..), stdArgs, Result (..), checkWith, quickCheck
  ) where

import Control.Monad.Reader (ReaderT, ask, local, runReaderT)
import Control.Monad.State.Strict (State, runState, state)
import Data.Word (Word64)
import Mini.Check.Random

-- A size to read and a seed to thread; the instances come from the stack.
newtype Gen a = Gen (ReaderT Int (State Seed) a)
  deriving newtype (Functor, Applicative, Monad)

runGen :: Gen a -> Int -> Seed -> (a, Seed)
runGen (Gen m) size = runState (runReaderT m size)

sample :: Int -> Word64 -> Gen a -> [a]
sample size seed0 g = go (mkSeed seed0)
  where
    go s = let (a, s') = runGen g size s in a : go s'

word64 :: Gen Word64
word64 = Gen (state nextWord64)

chooseInteger :: (Integer, Integer) -> Gen Integer
chooseInteger (a, b) = pick <$> word64
  where
    lo = min a b
    hi = max a b
    pick w = lo + toInteger w `mod` (hi - lo + 1)

chooseInt :: (Int, Int) -> Gen Int
chooseInt (a, b) = fromInteger <$> chooseInteger (toInteger a, toInteger b)

elements :: [a] -> Gen a
elements [] = error "Mini.Check.elements: empty list"
elements xs = (xs !!) <$> chooseInt (0, length xs - 1)

oneof :: [Gen a] -> Gen a
oneof [] = error "Mini.Check.oneof: empty list"
oneof gs = chooseInt (0, length gs - 1) >>= (gs !!)

frequency :: [(Int, Gen a)] -> Gen a
frequency table = chooseInt (1, sum (map fst table)) >>= pick table
  where
    pick ((w, g) : rest) k = if k <= w then g else pick rest (k - w)
    pick [] _ = error "Mini.Check.frequency: weights must be positive"

sized :: (Int -> Gen a) -> Gen a
sized f = Gen ask >>= f

resize :: Int -> Gen a -> Gen a
resize n (Gen m) = Gen (local (const n) m)

vectorOf :: Int -> Gen a -> Gen [a]
vectorOf n = sequenceA . replicate n

listOf :: Gen a -> Gen [a]
listOf g = sized (\n -> chooseInt (0, n) >>= (`vectorOf` g))

class Arbitrary a where
  arbitrary :: Gen a
  shrink :: a -> [a]
  shrink _ = []

instance Arbitrary Bool where
  arbitrary = elements [False, True]
  shrink True = [False]
  shrink False = []

instance Arbitrary Integer where
  arbitrary = sized (\n -> chooseInteger (negate (toInteger n), toInteger n))
  shrink = shrinkIntegral

instance Arbitrary Int where
  arbitrary = sized (\n -> chooseInt (negate n, n))
  shrink = shrinkIntegral

instance Arbitrary a => Arbitrary [a] where
  arbitrary = listOf arbitrary
  shrink = shrinkList shrink

shrinkIntegral :: Integral a => a -> [a]
shrinkIntegral n
  | n == 0 = []
  | otherwise =
      [negate n | n < 0, negate n > 0]
        ++ takeWhile (/= n) (0 : [n - d | d <- halves])
  where
    halves = drop 1 (takeWhile (/= 0) (iterate (`quot` 2) n))

shrinkList :: (a -> [a]) -> [a] -> [[a]]
shrinkList shr xs = concatMap (`removes` xs) chunkSizes ++ shrinkOne xs
  where
    chunkSizes = takeWhile (> 0) (iterate (`div` 2) (length xs))
    removes k ys
      | k > length ys = []
      | null rest = [[]]
      | otherwise = rest : map (chunk ++) (removes k rest)
      where
        (chunk, rest) = splitAt k ys
    shrinkOne [] = []
    shrinkOne (y : ys) =
      [y' : ys | y' <- shr y] ++ [y : ys' | ys' <- shrinkOne ys]

data Args = Args
  { numTests :: Int
  , maxSize :: Int
  , maxShrinks :: Int
  , seed :: Word64
  }

stdArgs :: Args
stdArgs = Args {numTests = 100, maxSize = 30, maxShrinks = 1000, seed = 1}

data Result
  = Passed Int
  | Failed {afterTests :: Int, shrinks :: Int, counterexample :: String}
  deriving (Eq, Show)

checkWith
  :: Show a => Args -> Gen a -> (a -> [a]) -> (a -> Bool) -> Result
checkWith args gen shr prop = go 0 (mkSeed (seed args))
  where
    go i s
      | i >= numTests args = Passed i
      | prop x = go (i + 1) s'
      | otherwise =
          let (k, smallest) = minimise 0 x
           in Failed (i + 1) k (show smallest)
      where
        (x, s') = runGen gen (i `mod` (maxSize args + 1)) s
    -- Greedy: the candidate list is lazy, so only candidates up to the
    -- first failing one are ever built.
    minimise k x
      | k >= maxShrinks args = (k, x)
      | otherwise = case filter (not . prop) (shr x) of
          y : _ -> minimise (k + 1) y
          [] -> (k, x)

quickCheck :: (Arbitrary a, Show a) => (a -> Bool) -> IO Bool
quickCheck prop = case checkWith stdArgs arbitrary shrink prop of
  Passed n -> True <$ putStrLn ("+++ OK, passed " ++ show n ++ " tests.")
  Failed n k cx -> do
    putStrLn ("*** Failed after " ++ show n ++ " tests and "
      ++ show k ++ " shrinks:")
    putStrLn cx
    pure False
