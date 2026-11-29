-- | Stage 5 checks: the interpreter on mtl, fuel, the REPL and the binary.
module Stage05 (main) where

import Data.List (isInfixOf, isPrefixOf)
import Harness
import Mini.Interp
import Mini.Parser (parseProgram)
import Mini.Repl (Outcome (..), runShell, step)
import Mini.Syntax
import Mini.Token
import System.Directory (createDirectoryIfMissing, doesFileExist, findExecutable)
import System.Environment (lookupEnv)
import System.Exit (ExitCode (..))
import System.FilePath ((</>))
import System.Process (readProcessWithExitCode)

program :: String -> [Located Stmt]
program src = either (error . ("test program doesn't parse: " ++) . show) id (parseProgram src)

runWith :: Config -> String -> (Either (Located EvalError) (), Store)
runWith cfg = runProgramWith cfg emptyStore . program

fuel :: Int -> Config
fuel n = defaultConfig {maxSteps = n}

-- Feed lines to the shell, as the REPL would, and collect every outcome.
session :: [String] -> IO [Outcome]
session ls = fst <$> runShell defaultConfig emptyStore (mapM step ls)

scratch :: FilePath
scratch = "build" </> "tmp" </> "stage05"

writeFixture :: FilePath -> String -> IO FilePath
writeFixture name body = do
  createDirectoryIfMissing True scratch
  let path = scratch </> name
  writeFile path body
  pure path

counting :: String
counting = "var n = 0; while n < 3 { n := n + 1 }"

endless :: String
endless = "var i = 0; while true { i := i + 1 }"

main :: IO ()
main =
  runStage
    "stage 5 · a real program"
    [ check
        "store survives errors"
        [ expect "the error"
            (Left (Located (Pos 1 12) DivideByZero))
            (fst (runWith defaultConfig "var x = 1; var y = x / 0"))
        , expect "variables set before it"
            (Just (VInt 1))
            (lookupVar "x" (snd (runWith defaultConfig "var x = 1; var y = x / 0")))
        , expect "lines printed before it"
            ["1"]
            (printed (snd (runWith defaultConfig "print 1; print 1 / 0")))
        ]
    , check
        "fuel"
        [ expect "8 steps fit in 8" (Right ()) (fst (runWith (fuel 8) counting))
        , expect "8 steps don't fit in 7"
            (Left (Located (Pos 1 12) (OutOfFuel 7)))
            (fst (runWith (fuel 7) counting))
        , expect "an endless loop stops at the while"
            (Left (Located (Pos 1 12) (OutOfFuel 5)))
            (fst (runWith (fuel 5) endless))
        , expect "with i at 2" (Just (VInt 2)) (lookupVar "i" (snd (runWith (fuel 5) endless)))
        , expect "the count restarts on each run"
            (Right ())
            (fst (runProgramWith (fuel 8) (snd (runWith (fuel 8) counting)) (program counting)))
        ]
    , check
        "echo"
        [ expect "echo on" ["3", "3"]
            (printed (snd (runWith defaultConfig {echo = True} "1 + 2; print 3")))
        , expect "echo off" ["3"]
            (printed (snd (runWith defaultConfig {echo = False} "1 + 2; print 3")))
        , expect "runProgram leaves echo off" ["4"]
            (printed (snd (runProgram emptyStore (program "1 + 1; print 4"))))
        ]
    , checkIO "step commands" $ do
        outs <- session
          [ ":env", "var b = 2", "var a = 1", ":env", ":env   ", ":reset", ":env"
          , ":frob", "   ", ":help", ":q", ":quit" ]
        pure
          [ expect ":env on an empty store" (Continue ["(no variables)"]) (outs !! 0)
          , expect ":env sorted by name" (Continue ["a = 1", "b = 2"]) (outs !! 3)
          , expect ":env with trailing spaces" (Continue ["a = 1", "b = 2"]) (outs !! 4)
          , expect ":reset" (Continue ["store cleared"]) (outs !! 5)
          , expect ":env after :reset" (Continue ["(no variables)"]) (outs !! 6)
          , expect "an unknown command"
              (Continue ["unknown command ':frob' (try :help)"]) (outs !! 7)
          , expect "a blank line" (Continue []) (outs !! 8)
          , satisfies ":help mentions :load" mentionsLoad (outs !! 9)
          , expect ":q" Quit (outs !! 10)
          , expect ":quit" Quit (outs !! 11)
          ]
    , checkIO "step programs" $ do
        outs <- session ["var x = 2", "x * 21", "1 + * 2", "var z = 1 / 0", "print x; x"]
        pure
          [ expect "a declaration prints nothing" (Continue []) (outs !! 0)
          , expect "an expression is echoed" (Continue ["42"]) (outs !! 1)
          , expect "a parse error report"
              (Continue ["<repl>:1:5: expected expression, found '*'", "  1 + * 2", "      ^"])
              (outs !! 2)
          , expect "a runtime error report"
              (Continue ["<repl>:1:1: division by zero", "  var z = 1 / 0", "  ^"])
              (outs !! 3)
          , expect "print, then an echo" (Continue ["2", "2"]) (outs !! 4)
          ]
    , checkIO ":load" $ do
        good <- writeFixture "fact.mini" "# factorial\nvar n = 5;\nvar acc = 1;\nwhile n > 0 {\n  acc := acc * n;\n  n := n - 1\n}\nprint acc;\nacc + 1\n"
        broken <- writeFixture "broken.mini" "var a = 1;\nprint a;\nvar = 2\n"
        bad <- writeFixture "bad.mini" "var x = 6;\nprint x * 7;\nvar y = x / (x - 6);\nprint 1\n"
        let missing = scratch </> "missing.mini"
        outs <- session [":load " ++ good, ":load " ++ missing, ":load " ++ broken, ":load " ++ bad, ":env"]
        pure
          [ expect "a good file: its output, then loaded"
              (Continue ["120", "loaded " ++ good]) (outs !! 0)
          , satisfies "a missing file" (startsWith ("cannot read " ++ missing ++ ": ")) (outs !! 1)
          , expect "a parse error on line 3"
              (Continue [broken ++ ":3:5: expected identifier, found '='", "  var = 2", "      ^"])
              (outs !! 2)
          , expect "a runtime error after some output"
              (Continue ["42", bad ++ ":3:1: division by zero", "  var y = x / (x - 6);", "  ^"])
              (outs !! 3)
          , expect "variables set before the error stay"
              (Continue ["acc = 120", "n = 0", "x = 6"]) (outs !! 4)
          ]
    , checkIO "output drained" $ do
        outs <- session ["print 1", "print 2", ":env"]
        pure
          [ expect "first command" (Continue ["1"]) (outs !! 0)
          , expect "second command doesn't repeat the first" (Continue ["2"]) (outs !! 1)
          ]
    , checkIO "the binary" (binaryMatches "tests/fixtures/session05")
    ]
  where
    mentionsLoad (Continue ls) = any (":load" `isInfixOf`) ls
    mentionsLoad Quit = False
    startsWith p (Continue (l : _)) = p `isPrefixOf` l
    startsWith _ _ = False

-- Pipe a transcript's input into the built REPL and compare stdout exactly.
binaryMatches :: FilePath -> IO [Assertion]
binaryMatches fixture = do
  found <- findMini
  case found of
    Nothing -> pure [holds "the mini binary wasn't built: see the build error above" False]
    Just bin -> do
      input <- readFile (fixture ++ ".in")
      want <- readFile (fixture ++ ".out")
      (code, out, err) <- readProcessWithExitCode bin [] input
      pure
        [ expect "exit code" ExitSuccess code
        , expect "stderr" "" err
        , expect ("stdout for " ++ fixture ++ ".in") (lines want) (lines out)
        , holds "stdout ends with a newline" ("\n" `isSuffixOf'` out)
        ]
  where
    isSuffixOf' s t = reverse s `isPrefixOf` reverse t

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
