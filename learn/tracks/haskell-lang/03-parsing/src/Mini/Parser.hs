-- | Stage 3 · the expression grammar. One parser per precedence level
-- (README · rule 10), each built from the next tighter one.
module Mini.Parser (expr, parseExpr) where

import Mini.Lexer (lexMini)
import Mini.Parser.Core
import Mini.Syntax

expr :: Parser Expr
expr = undefined

parseExpr :: String -> Either ParseError Expr
parseExpr src = undefined
