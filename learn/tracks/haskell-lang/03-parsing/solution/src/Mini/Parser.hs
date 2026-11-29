module Mini.Parser (expr, parseExpr) where

import Mini.Lexer (lexMini)
import Mini.Parser.Core
import Mini.Syntax

expr :: Parser Expr
expr = letE <|> ifE <|> orE <?> "expression"
  where
    letE =
      Let <$ keyword "let" <*> identifier <* sym "="
        <*> expr <* keyword "in" <*> expr
    ifE =
      If <$ keyword "if" <*> expr
        <* keyword "then" <*> expr
        <* keyword "else" <*> expr

binOp :: [(String, BinOp)] -> Parser (Expr -> Expr -> Expr)
binOp table =
  foldr1 (<|>) [Binary op <$ sym s | (s, op) <- table] <?> "operator"

orE, andE, cmpE, addE, mulE, unaryE, atom :: Parser Expr
orE = andE `chainl1` binOp [("||", Or)]
andE = cmpE `chainl1` binOp [("&&", And)]
cmpE = mk <$> addE <*> optional ((,) <$> binOp cmps <*> addE)
  where
    cmps =
      [ ("==", Eq), ("!=", Ne), ("<=", Le)
      , (">=", Ge), ("<", Lt), (">", Gt) ]
    mk a Nothing = a
    mk a (Just (f, b)) = f a b
addE = mulE `chainl1` binOp [("+", Add), ("-", Sub)]
mulE = (unaryE <?> "expression") `chainl1` ops
  where
    ops = binOp [("*", Mul), ("/", Div), ("%", Mod)]
unaryE =
  (Unary Neg <$ sym "-" <*> unaryE)
    <|> (Unary Not <$ keyword "not" <*> unaryE)
    <|> atom
atom =
  (IntE <$> integer)
    <|> (BoolE True <$ keyword "true")
    <|> (BoolE False <$ keyword "false")
    <|> (Var <$> identifier)
    <|> between (sym "(") (sym ")") expr

parseExpr :: String -> Either ParseError Expr
parseExpr = parse expr . lexMini
