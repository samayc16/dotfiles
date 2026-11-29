-- | Stage 5 · the REPL: the IO shell around the pure interpreter. It needs
-- Config, clearOutput and runProgramWith from your new Mini.Interp.
module Mini.Repl (Shell, Outcome (..), step, runShell, main) where

import Control.Exception (IOException, try)
import Control.Monad.IO.Class (liftIO)
import Control.Monad.Reader (ReaderT, ask, local, runReaderT)
import Control.Monad.State.Strict (StateT, get, put, runStateT)
import Mini.Interp
import Mini.Lexer (excerpt)
import Mini.Parser (parseProgram)
import Mini.Parser.Core (ParseError (..), renderError)
import Mini.Pretty (pretty)
import Mini.Token
import System.IO (hFlush, isEOF, stdout)

type Shell = ReaderT Config (StateT Store IO)

data Outcome = Continue [String] | Quit
  deriving (Eq, Show)

runShell :: Config -> Store -> Shell a -> IO (a, Store)
runShell cfg st m = undefined

-- | One line of input, to the lines to print.
step :: String -> Shell Outcome
step line = undefined

main :: IO ()
main = undefined
