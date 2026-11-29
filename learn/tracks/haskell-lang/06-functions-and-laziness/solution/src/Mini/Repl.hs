module Mini.Repl (Shell, Outcome (..), step, runShell, main) where

import Control.Exception (IOException, try)
import Control.Monad.Except (ExceptT, liftEither, runExceptT, throwError)
import Control.Monad.IO.Class (liftIO)
import Control.Monad.Reader (ReaderT, ask, local, runReaderT)
import Control.Monad.State.Strict (StateT, get, put, runStateT)
import Data.Char (isSpace)
import Data.List (dropWhileEnd, isPrefixOf)
import Data.Map.Strict qualified as Map
import Mini.Interp
import Mini.Lexer (excerpt)
import Mini.Parser (parseProgram)
import Mini.Parser.Core (ParseError (..), renderError)
import Mini.Pretty (pretty)
import Mini.Token
import System.Environment (getArgs)
import System.IO (hFlush, isEOF, readFile', stdout)
import System.IO.Error (ioeGetErrorString)

type Shell = ReaderT Config (StateT Store IO)

data Outcome = Continue [String] | Quit
  deriving (Eq, Show)

runShell :: Config -> Store -> Shell a -> IO (a, Store)
runShell cfg st m = runStateT (runReaderT m cfg) st

step :: String -> Shell Outcome
step raw = case words input of
  [] -> pure (Continue [])
  [":quit"] -> pure Quit
  [":q"] -> pure Quit
  [":help"] -> pure (Continue helpText)
  [":env"] -> Continue . showEnv <$> get
  [":reset"] -> Continue ["store cleared"] <$ put emptyStore
  [":load", path] -> Continue <$> recover (load path)
  (c : _)
    | ":" `isPrefixOf` c ->
        pure (Continue ["unknown command '" ++ c ++ "' (try :help)"])
  _ -> Continue <$> local withEcho (recover (runSource "<repl>" input))
  where
    input = dropWhileEnd isSpace (dropWhile isSpace raw)
    withEcho cfg = cfg {echo = True}

-- Errors end a command, not the session: both outcomes become output lines.
recover :: ExceptT [String] Shell [String] -> Shell [String]
recover m = either id id <$> runExceptT m

load :: FilePath -> ExceptT [String] Shell [String]
load path = do
  r <- liftIO (try (readFile' path))
  src <- liftEither (either (Left . cannot) Right r)
  out <- local (\cfg -> cfg {echo = False}) (runSource path src)
  pure (out ++ ["loaded " ++ path])
  where
    cannot :: IOException -> [String]
    cannot e = ["cannot read " ++ path ++ ": " ++ ioeGetErrorString e]

runSource :: String -> String -> ExceptT [String] Shell [String]
runSource name src = do
  prog <- liftEither (either (Left . parseReport) Right (parseProgram src))
  cfg <- ask
  (r, st) <- runProgramWith cfg <$> get <*> pure prog
  put (clearOutput st)
  case r of
    Right () -> pure (printed st)
    Left (Located p e) ->
      throwError (printed st ++ report p (showPos p ++ ": " ++ pretty e))
  where
    parseReport e = report (errPos e) (renderError e)
    report p msg = (name ++ ":" ++ msg) : lines (excerpt src p)

showEnv :: Store -> [String]
showEnv st = case Map.toAscList (vars st) of
  [] -> ["(no variables)"]
  kvs -> [x ++ " = " ++ pretty v | (x, v) <- kvs]

helpText :: [String]
helpText =
  [ "statements: var x = e; x := e; print e;"
  , "  while c { ... }; def f x = e"
  , ":env      list variables"
  , ":load F   run the statements in file F"
  , ":reset    forget all variables"
  , ":quit     leave (or Ctrl-D)"
  ]

main :: IO ()
main = do
  args <- getArgs
  let start = mapM_ (\f -> step (":load " ++ f) >>= say) args
  _ <- runShell defaultConfig emptyStore (start >> loop)
  pure ()
  where
    say (Continue ls) = liftIO (mapM_ putStrLn ls)
    say Quit = pure ()
    loop = do
      liftIO (putStr "mini> " >> hFlush stdout)
      done <- liftIO isEOF
      if done
        then liftIO (putStrLn "")
        else do
          l <- liftIO getLine
          o <- step l
          case o of
            Quit -> pure ()
            Continue ls -> liftIO (mapM_ putStrLn ls) >> loop
