use crate::token::{Token, TokenKind};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Lexer {
            chars: source.chars().collect(),
            pos: 0,
            line: 1,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token()?;
            let is_eof = tok.kind == TokenKind::Eof;
            tokens.push(tok);
            if is_eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek();
        if c == Some('\n') {
            self.line += 1;
        }
        self.pos += 1;
        c
    }

    fn make(&self, kind: TokenKind, line: usize) -> Token {
        Token { kind, line }
    }

    fn next_token(&mut self) -> Result<Token, String> {
        loop {
            match self.peek() {
                Some(' ') | Some('\t') | Some('\r') => {
                    self.advance();
                }
                Some('#') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                _ => break,
            }
        }

        let line = self.line;

        let c = match self.advance() {
            Some(c) => c,
            None => return Ok(self.make(TokenKind::Eof, line)),
        };

        match c {
            '\n' => Ok(self.make(TokenKind::Newline, line)),
            '+' => Ok(self.make(TokenKind::Plus, line)),
            '-' => Ok(self.make(TokenKind::Minus, line)),
            '*' => Ok(self.make(TokenKind::Star, line)),
            '/' => Ok(self.make(TokenKind::Slash, line)),
            '%' => Ok(self.make(TokenKind::Percent, line)),
            '(' => Ok(self.make(TokenKind::LParen, line)),
            ')' => Ok(self.make(TokenKind::RParen, line)),
            '{' => Ok(self.make(TokenKind::LBrace, line)),
            '}' => Ok(self.make(TokenKind::RBrace, line)),
            ',' => Ok(self.make(TokenKind::Comma, line)),
            ';' => Ok(self.make(TokenKind::Semicolon, line)),
            '=' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make(TokenKind::EqualEqual, line))
                } else {
                    Ok(self.make(TokenKind::Equal, line))
                }
            }
            '!' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make(TokenKind::BangEqual, line))
                } else {
                    Ok(self.make(TokenKind::Bang, line))
                }
            }
            '<' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make(TokenKind::LessEqual, line))
                } else {
                    Ok(self.make(TokenKind::Less, line))
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make(TokenKind::GreaterEqual, line))
                } else {
                    Ok(self.make(TokenKind::Greater, line))
                }
            }
            '"' => self.string(line),
            c if c.is_ascii_digit() => self.number(c, line),
            c if c.is_alphabetic() || c == '_' => Ok(self.identifier(c, line)),
            other => Err(format!("line {line}: unexpected character '{other}'")),
        }
    }

    fn string(&mut self, line: usize) -> Result<Token, String> {
        let mut s = String::new();
        loop {
            match self.advance() {
                Some('"') => return Ok(self.make(TokenKind::Str(s), line)),
                Some('\\') => match self.advance() {
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    Some(other) => s.push(other),
                    None => return Err(format!("line {line}: unterminated string")),
                },
                Some(c) => s.push(c),
                None => return Err(format!("line {line}: unterminated string")),
            }
        }
    }

    fn number(&mut self, first: char, line: usize) -> Result<Token, String> {
        let mut s = String::new();
        s.push(first);
        while let Some(c) = self.peek() {
            let is_decimal_point = c == '.' && self.peek_next().is_some_and(|n| n.is_ascii_digit());
            if c.is_ascii_digit() || is_decimal_point {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }
        let value: f64 = s
            .parse()
            .map_err(|_| format!("line {line}: invalid number literal '{s}'"))?;
        Ok(self.make(TokenKind::Number(value), line))
    }

    fn identifier(&mut self, first: char, line: usize) -> Token {
        let mut s = String::new();
        s.push(first);
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                s.push(c);
                self.advance();
            } else {
                break;
            }
        }
        let kind = match s.as_str() {
            "let" => TokenKind::Let,
            "fn" => TokenKind::Fn,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "return" => TokenKind::Return,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "nil" => TokenKind::Nil,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            _ => TokenKind::Ident(s),
        };
        self.make(kind, line)
    }
}
