-- | Stage 6 · your QuickCheck. README · rules 8 to 15 are exact, because
-- the checks compare outputs.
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

newtype Gen a = Gen (ReaderT Int (State Seed) a)
  deriving newtype (Functor, Applicative, Monad)

-- | Size, then seed.
runGen :: Gen a -> Int -> Seed -> (a, Seed)
runGen g size s = undefined

-- | Size, then seed; an endless list of results.
sample :: Int -> Word64 -> Gen a -> [a]
sample size seed0 g = undefined

chooseInteger :: (Integer, Integer) -> Gen Integer
chooseInteger range = undefined

chooseInt :: (Int, Int) -> Gen Int
chooseInt range = undefined

elements :: [a] -> Gen a
elements xs = undefined

oneof :: [Gen a] -> Gen a
oneof gs = undefined

frequency :: [(Int, Gen a)] -> Gen a
frequency table = undefined

sized :: (Int -> Gen a) -> Gen a
sized f = undefined

resize :: Int -> Gen a -> Gen a
resize n g = undefined

vectorOf :: Int -> Gen a -> Gen [a]
vectorOf n g = undefined

listOf :: Gen a -> Gen [a]
listOf g = undefined

class Arbitrary a where
  arbitrary :: Gen a
  shrink :: a -> [a]
  shrink _ = []

instance Arbitrary Bool where
  arbitrary = undefined
  shrink b = undefined

instance Arbitrary Integer where
  arbitrary = undefined
  shrink n = undefined

instance Arbitrary Int where
  arbitrary = undefined
  shrink n = undefined

instance Arbitrary a => Arbitrary [a] where
  arbitrary = undefined
  shrink xs = undefined

shrinkIntegral :: Integral a => a -> [a]
shrinkIntegral n = undefined

shrinkList :: (a -> [a]) -> [a] -> [[a]]
shrinkList shr xs = undefined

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
checkWith args gen shr prop = undefined

quickCheck :: (Arbitrary a, Show a) => (a -> Bool) -> IO Bool
quickCheck prop = undefined
