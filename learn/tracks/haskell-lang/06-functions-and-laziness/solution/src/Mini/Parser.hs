module Mini.Parser
  ( expr, parseExpr, stmt, program, parseProgram
  ) where

import Mini.Lexer (lexMini)
import Mini.Parser.Core
import Mini.Syntax
import Mini.Token

expr :: Parser Expr
expr = letE <|> ifE <|> lamE <|> orE <?> "expression"
  where
    letE = keyword "let" *> (letRec <|> letPlain)
    letPlain =
      Let <$> identifier <* sym "=" <*> expr <* keyword "in" <*> expr
    letRec = do
      keyword "rec"
      f <- identifier
      x <- identifier
      xs <- many identifier
      body <- sym "=" *> expr
      e <- keyword "in" *> expr
      pure (LetRec f x (foldr Lam body xs) e)
    ifE =
      If <$ keyword "if" <*> expr
        <* keyword "then" <*> expr
        <* keyword "else" <*> expr
    lamE =
      flip (foldr Lam) <$ sym "\\" <*> some identifier <* sym "->" <*> expr

binOp :: [(String, BinOp)] -> Parser (Expr -> Expr -> Expr)
binOp table =
  foldr1 (<|>) [Binary op <$ sym s | (s, op) <- table] <?> "operator"

orE, andE, cmpE, addE, mulE, unaryE, appE, atom :: Parser Expr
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
    <|> appE
appE = foldl App <$> atom <*> many (atom <?> "argument")
atom =
  (IntE <$> integer)
    <|> (BoolE True <$ keyword "true")
    <|> (BoolE False <$ keyword "false")
    <|> (Var <$> identifier)
    <|> between (sym "(") (sym ")") expr

parseExpr :: String -> Either ParseError Expr
parseExpr = parse expr . lexMini

stmt :: Parser (Located Stmt)
stmt = do
  p <- getPos
  s <- varDecl <|> printS <|> whileS <|> defS <|> exprOrAssign p
  pure (Located p s)
  where
    varDecl = VarDecl <$ keyword "var" <*> identifier <* sym "=" <*> expr
    printS = Print <$ keyword "print" <*> expr
    whileS = While <$ keyword "while" <*> expr <*> block
    block = between (sym "{") (sym "}") stmts
    defS =
      Def <$ keyword "def" <*> identifier <*> some identifier
        <* sym "=" <*> expr
    -- Which statement this is depends on what was parsed: Monad, not Applicative.
    exprOrAssign p = do
      e <- expr
      rhs <- optional (sym ":=" *> expr)
      case (e, rhs) of
        (_, Nothing) -> pure (ExprStmt e)
        (Var x, Just r) -> pure (Assign x r)
        (_, Just _) -> failAt p "only a variable can be assigned to"

-- Statements are separated by ';'. It may be left out after a '}' and after
-- the last statement.
stmts :: Parser [Located Stmt]
stmts = ((stmt <?> "statement") >>= \s -> (s :) <$> after s) <|> pure []
  where
    after s
      | endsWithBrace (unLoc s) = (sym ";" *> stmts) <|> stmts
      | otherwise = (sym ";" *> stmts) <|> pure []
    endsWithBrace While {} = True
    endsWithBrace _ = False

program :: Parser [Located Stmt]
program = stmts

parseProgram :: String -> Either ParseError [Located Stmt]
parseProgram = parse program . lexMini
