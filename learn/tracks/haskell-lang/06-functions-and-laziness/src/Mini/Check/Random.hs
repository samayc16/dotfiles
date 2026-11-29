-- | SplitMix64, the generator QuickCheck itself uses. Provided by the track.
module Mini.Check.Random (Seed, mkSeed, nextWord64) where

import Data.Bits (shiftR, xor)
import Data.Word (Word64)

newtype Seed = Seed Word64 deriving (Eq, Show)

mkSeed :: Word64 -> Seed
mkSeed = Seed

nextWord64 :: Seed -> (Word64, Seed)
nextWord64 (Seed s) = (mix s', Seed s')
  where
    s' = s + 0x9e3779b97f4a7c15
    mix z0 =
      let z1 = (z0 `xor` (z0 `shiftR` 30)) * 0xbf58476d1ce4e5b9
          z2 = (z1 `xor` (z1 `shiftR` 27)) * 0x94d049bb133111eb
       in z2 `xor` (z2 `shiftR` 31)
