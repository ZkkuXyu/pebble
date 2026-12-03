use crate::ast::{BinOp, Expr, LogicalOp, Stmt, UnOp};
use crate::token::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

type PResult<T> = Result<T, String>;

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    pub fn parse_program(&mut self) -> PResult<Vec<Stmt>> {
        let mut stmts = Vec::new();
        self.skip_separators();
        while !self.check(&TokenKind::Eof) {
            stmts.push(self.statement()?);
            self.skip_separators();
        }
        Ok(stmts)
    }

    // ---- helpers ----

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn line(&self) -> usize {
        self.peek().line
    }

    fn check(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind, what: &str) -> PResult<Token> {
        if self.check(&kind) {
            Ok(self.advance())
        } else {
            Err(format!(
                "line {}: expected {what}, found {:?}",
                self.line(),
                self.peek().kind
            ))
        }
    }

    fn expect_ident(&mut self) -> PResult<String> {
        match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(format!(
                "line {}: expected identifier, found {other:?}",
                self.line()
            )),
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    fn skip_separators(&mut self) {
        while self.check(&TokenKind::Newline) || self.check(&TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn end_statement(&mut self) -> PResult<()> {
        if self.check(&TokenKind::RBrace) || self.check(&TokenKind::Eof) {
            return Ok(());
        }
        if self.matches(&TokenKind::Semicolon) || self.matches(&TokenKind::Newline) {
            return Ok(());
        }
        Err(format!(
            "line {}: expected end of statement, found {:?}",
            self.line(),
            self.peek().kind
        ))
    }

    // ---- statements ----

    fn statement(&mut self) -> PResult<Stmt> {
        match self.peek().kind {
            TokenKind::Let => self.let_stmt(),
            TokenKind::If => self.if_stmt(),
            TokenKind::While => self.while_stmt(),
            TokenKind::Return => self.return_stmt(),
            TokenKind::LBrace => Ok(Stmt::Block(self.block()?)),
            _ => self.expr_stmt(),
        }
    }

    fn let_stmt(&mut self) -> PResult<Stmt> {
        self.advance(); // let
        let name = self.expect_ident()?;
        self.expect(TokenKind::Equal, "'=' after let binding name")?;
        let value = self.expression()?;
        self.end_statement()?;
        Ok(Stmt::Let(name, value))
    }

    fn if_stmt(&mut self) -> PResult<Stmt> {
        self.advance(); // if
        self.expect(TokenKind::LParen, "'(' after if")?;
        let cond = self.expression()?;
        self.expect(TokenKind::RParen, "')' after if condition")?;
        self.skip_newlines();
        let then_branch = self.block()?;
        self.skip_newlines();
        let else_branch = if self.matches(&TokenKind::Else) {
            self.skip_newlines();
            if self.check(&TokenKind::If) {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If(cond, then_branch, else_branch))
    }

    fn while_stmt(&mut self) -> PResult<Stmt> {
        self.advance(); // while
        self.expect(TokenKind::LParen, "'(' after while")?;
        let cond = self.expression()?;
        self.expect(TokenKind::RParen, "')' after while condition")?;
        self.skip_newlines();
        let body = self.block()?;
        Ok(Stmt::While(cond, body))
    }

    fn return_stmt(&mut self) -> PResult<Stmt> {
        let line = self.line();
        self.advance(); // return
        if self.check(&TokenKind::Semicolon)
            || self.check(&TokenKind::Newline)
            || self.check(&TokenKind::RBrace)
            || self.check(&TokenKind::Eof)
        {
            self.end_statement()?;
            return Ok(Stmt::Return(None, line));
        }
        let value = self.expression()?;
        self.end_statement()?;
        Ok(Stmt::Return(Some(value), line))
    }

    fn expr_stmt(&mut self) -> PResult<Stmt> {
        let expr = self.expression()?;
        self.end_statement()?;
        Ok(Stmt::Expr(expr))
    }

    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut stmts = Vec::new();
        self.skip_separators();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            stmts.push(self.statement()?);
            self.skip_separators();
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(stmts)
    }

    // ---- expressions (precedence climbing) ----

    fn expression(&mut self) -> PResult<Expr> {
        self.assignment()
    }

    fn assignment(&mut self) -> PResult<Expr> {
        let expr = self.or_expr()?;
        if self.check(&TokenKind::Equal) {
            let line = self.line();
            if let Expr::Ident(name, _) = expr {
                self.advance();
                let value = self.assignment()?;
                return Ok(Expr::Assign(name, Box::new(value), line));
            }
            return Err(format!("line {line}: invalid assignment target"));
        }
        Ok(expr)
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut expr = self.and_expr()?;
        while self.matches(&TokenKind::Or) {
            let rhs = self.and_expr()?;
            expr = Expr::Logical(Box::new(expr), LogicalOp::Or, Box::new(rhs));
        }
        Ok(expr)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut expr = self.equality()?;
        while self.matches(&TokenKind::And) {
            let rhs = self.equality()?;
            expr = Expr::Logical(Box::new(expr), LogicalOp::And, Box::new(rhs));
        }
        Ok(expr)
    }

    fn equality(&mut self) -> PResult<Expr> {
        let mut expr = self.comparison()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqualEqual => BinOp::Eq,
                TokenKind::BangEqual => BinOp::NotEq,
                _ => break,
            };
            let line = self.line();
            self.advance();
            let rhs = self.comparison()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs), line);
        }
        Ok(expr)
    }

    fn comparison(&mut self) -> PResult<Expr> {
        let mut expr = self.term()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Less => BinOp::Lt,
                TokenKind::LessEqual => BinOp::LtEq,
                TokenKind::Greater => BinOp::Gt,
                TokenKind::GreaterEqual => BinOp::GtEq,
                _ => break,
            };
            let line = self.line();
            self.advance();
            let rhs = self.term()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs), line);
        }
        Ok(expr)
    }

    fn term(&mut self) -> PResult<Expr> {
        let mut expr = self.factor()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let line = self.line();
            self.advance();
            let rhs = self.factor()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs), line);
        }
        Ok(expr)
    }

    fn factor(&mut self) -> PResult<Expr> {
        let mut expr = self.unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let line = self.line();
            self.advance();
            let rhs = self.unary()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs), line);
        }
        Ok(expr)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let line = self.line();
        match self.peek().kind {
            TokenKind::Minus => {
                self.advance();
                let rhs = self.unary()?;
                Ok(Expr::Unary(UnOp::Neg, Box::new(rhs), line))
            }
            TokenKind::Bang => {
                self.advance();
                let rhs = self.unary()?;
                Ok(Expr::Unary(UnOp::Not, Box::new(rhs), line))
            }
            _ => self.call(),
        }
    }

    fn call(&mut self) -> PResult<Expr> {
        let mut expr = self.primary()?;
        loop {
            if self.check(&TokenKind::LParen) {
                let line = self.line();
                self.advance();
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        args.push(self.expression()?);
                        if !self.matches(&TokenKind::Comma) {
                            break;
                        }
                        self.skip_newlines();
                    }
                }
                self.expect(TokenKind::RParen, "')' after arguments")?;
                expr = Expr::Call(Box::new(expr), args, line);
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let line = self.line();
        match self.peek().kind.clone() {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::Number(n))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Expr::Nil)
            }
            TokenKind::Ident(name) => {
                self.advance();
                Ok(Expr::Ident(name, line))
            }
            TokenKind::LParen => {
                self.advance();
                self.skip_newlines();
                let expr = self.expression()?;
                self.skip_newlines();
                self.expect(TokenKind::RParen, "')' after expression")?;
                Ok(expr)
            }
            TokenKind::Fn => {
                self.advance();
                self.expect(TokenKind::LParen, "'(' after fn")?;
                let mut params = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        params.push(self.expect_ident()?);
                        if !self.matches(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(TokenKind::RParen, "')' after parameters")?;
                self.skip_newlines();
                let body = self.block()?;
                Ok(Expr::FnExpr(params, body))
            }
            other => Err(format!("line {line}: unexpected token {other:?}")),
        }
    }
}
