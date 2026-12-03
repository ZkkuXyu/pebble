#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogicalOp {
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Number(f64),
    Str(String),
    Bool(bool),
    Nil,
    Ident(String, usize),
    Assign(String, Box<Expr>, usize),
    Unary(UnOp, Box<Expr>, usize),
    Binary(Box<Expr>, BinOp, Box<Expr>, usize),
    Logical(Box<Expr>, LogicalOp, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>, usize),
    FnExpr(Vec<String>, Vec<Stmt>),
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let(String, Expr),
    Expr(Expr),
    If(Expr, Vec<Stmt>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>),
    Return(Option<Expr>, usize),
    Block(Vec<Stmt>),
}
