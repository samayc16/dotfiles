-- | The checks' harness: provided by the track, read-only. Uses only base, so
-- every stage's tests build offline.
module Harness
  ( Check, Assertion, check, checkIO
  , expect, holds, satisfies, expectIO, ioHolds
  , runStage
  ) where

import Control.Exception (SomeException, displayException, evaluate, try)
import Data.IORef (modifyIORef', newIORef, readIORef)
import Data.List (isInfixOf)
import System.Exit (exitFailure)
import System.IO
import System.Timeout (timeout)

-- | One case inside a check: Nothing when it holds, else what went wrong.
newtype Assertion = Assertion (IO (Maybe String))

-- | A named check: its cases run in order and the first failure is reported.
data Check = Check String (IO [Assertion])

check :: String -> [Assertion] -> Check
check name = Check name . pure

-- | A check whose cases need IO to set up (temp files, a built binary).
checkIO :: String -> IO [Assertion] -> Check
checkIO = Check

-- | @expect what expected actual@: the case passes when they are equal.
expect :: (Eq a, Show a) => String -> a -> a -> Assertion
expect what want got = Assertion $ do
  r <- guarded (evaluate (got == want))
  case r of
    Left why -> pure (Just (what ++ "\n" ++ why))
    Right True -> pure Nothing
    Right False -> do
      w <- render want
      g <- render got
      pure (Just (what ++ "\n" ++ "expected " ++ w ++ "\n" ++ "got      " ++ g))

-- | Passes when the condition is True; @what@ says what should hold.
holds :: String -> Bool -> Assertion
holds what ok = Assertion $ do
  r <- guarded (evaluate ok)
  pure $ case r of
    Left why -> Just (what ++ "\n" ++ why)
    Right True -> Nothing
    Right False -> Just what

-- | Passes when the predicate holds for the value, which is shown otherwise.
satisfies :: Show a => String -> (a -> Bool) -> a -> Assertion
satisfies what ok x = Assertion $ do
  r <- guarded (evaluate (ok x))
  case r of
    Left why -> pure (Just (what ++ "\n" ++ why))
    Right True -> pure Nothing
    Right False -> do
      g <- render x
      pure (Just (what ++ "\n" ++ "got " ++ g))

expectIO :: (Eq a, Show a) => String -> a -> IO a -> Assertion
expectIO what want act = Assertion $ do
  r <- guarded act
  case r of
    Left why -> pure (Just (what ++ "\n" ++ why))
    Right got -> let Assertion a = expect what want got in a

ioHolds :: String -> IO Bool -> Assertion
ioHolds what act = Assertion $ do
  r <- guarded act
  case r of
    Left why -> pure (Just (what ++ "\n" ++ why))
    Right ok -> let Assertion a = holds what ok in a

-- | Show a value, even if showing it blows up; long values are cut short.
render :: Show a => a -> IO String
render x = do
  r <- guarded (evaluate (forceString (cut (show x))))
  pure (either id id r)
  where
    cut s = if length (take 401 s) > 400 then take 400 s ++ " …" else s
    forceString s = length s `seq` s

limitMicros :: Int
limitMicros = 3000000

-- | Run an action, turning exceptions and runaway loops into messages.
guarded :: IO a -> IO (Either String a)
guarded act = do
  r <- timeout limitMicros (try act)
  pure $ case r of
    Nothing -> Left "took longer than 3s: an endless loop, or forcing an infinite list?"
    Just (Left e) -> Left (explain e)
    Just (Right v) -> Right v

explain :: SomeException -> String
explain e
  | "Prelude.undefined" `isInfixOf` msg = "not written yet (still undefined)"
  | "TODO" `isInfixOf` msg = "not written yet (" ++ firstLine ++ ")"
  | "<<loop>>" `isInfixOf` msg = "<<loop>>: a value defined in terms of itself"
  | otherwise = "crashed: " ++ firstLine
  where
    msg = displayException e
    firstLine = takeWhile (/= '\n') msg

-- | Run the checks, one line each, and exit non-zero unless all pass.
runStage :: String -> [Check] -> IO ()
runStage title checks = do
  hSetEncoding stdout utf8
  hSetBuffering stdout LineBuffering
  putStrLn title
  passed <- newIORef (0 :: Int)
  mapM_ (runCheck passed) checks
  n <- readIORef passed
  let total = length checks
  putStrLn ("  " ++ show n ++ " of " ++ show total ++ " checks pass")
  putStrLn ""
  if n == total then pure () else exitFailure
  where
    runCheck passed (Check name setup) = do
      prepared <- guarded setup
      outcome <- case prepared of
        Left why -> pure (Just ("could not set up\n" ++ why))
        Right cases -> firstFailure cases
      case outcome of
        Nothing -> modifyIORef' passed (+ 1) >> putStrLn ("✓ " ++ name)
        Just detail -> do
          let (headline, rest) = break (== '\n') detail
          putStrLn ("✗ " ++ name ++ ": " ++ headline)
          mapM_ (putStrLn . ("    " ++)) (lines (drop 1 rest))
      hFlush stdout
    firstFailure [] = pure Nothing
    firstFailure (Assertion a : rest) = do
      r <- a
      maybe (firstFailure rest) (pure . Just) r
