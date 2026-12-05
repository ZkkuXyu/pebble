use crate::ast::{BinOp, Expr, LogicalOp, Stmt, UnOp};
use crate::environment::{self, Env};
use crate::value::{Function, Value};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

enum Flow {
    Normal,
    Return(Value),
}

pub struct Interpreter {
    globals: Env,
    #[allow(dead_code)]
    out: Rc<RefCell<dyn Write>>,
}

impl Interpreter {
    pub fn new(out: Rc<RefCell<dyn Write>>) -> Self {
        let globals = environment::new_global();
        register_builtins(&globals, Rc::clone(&out));
        Interpreter { globals, out }
    }

    pub fn run(&mut self, stmts: &[Stmt]) -> Result<(), String> {
        let env = Rc::clone(&self.globals);
        self.exec_block(stmts, &env)?;
        Ok(())
    }

    /// Looks up a top-level name (typically a `fn` defined by a script
    /// that's already been `run`) and calls it with `args`. This is the
    /// embedding entry point: a host runs a script once to let it define
    /// its functions, then calls into those functions repeatedly without
    /// re-parsing the source each time.
    pub fn call_global(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        let callee = environment::get(&self.globals, name)
            .map_err(|e| format!("cannot call '{name}': {e}"))?;
        self.call(callee, args, 0)
    }

    fn exec_block(&mut self, stmts: &[Stmt], env: &Env) -> Result<Flow, String> {
        for stmt in stmts {
            match self.exec_stmt(stmt, env)? {
                Flow::Normal => {}
                ret @ Flow::Return(_) => return Ok(ret),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_stmt(&mut self, stmt: &Stmt, env: &Env) -> Result<Flow, String> {
        match stmt {
            Stmt::Let(name, expr) => {
                let value = self.eval(expr, env)?;
                environment::define(env, name, value);
                Ok(Flow::Normal)
            }
            Stmt::Expr(expr) => {
                self.eval(expr, env)?;
                Ok(Flow::Normal)
            }
            Stmt::Block(body) => {
                let inner = environment::child(env);
                self.exec_block(body, &inner)
            }
            Stmt::If(cond, then_branch, else_branch) => {
                if self.eval(cond, env)?.truthy() {
                    let inner = environment::child(env);
                    self.exec_block(then_branch, &inner)
                } else if let Some(else_branch) = else_branch {
                    let inner = environment::child(env);
                    self.exec_block(else_branch, &inner)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While(cond, body) => {
                while self.eval(cond, env)?.truthy() {
                    let inner = environment::child(env);
                    match self.exec_block(body, &inner)? {
                        Flow::Normal => {}
                        ret @ Flow::Return(_) => return Ok(ret),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Return(expr, _line) => {
                let value = match expr {
                    Some(e) => self.eval(e, env)?,
                    None => Value::Nil,
                };
                Ok(Flow::Return(value))
            }
        }
    }

    fn eval(&mut self, expr: &Expr, env: &Env) -> Result<Value, String> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::Str(s) => Ok(Value::Str(Rc::new(s.clone()))),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Nil => Ok(Value::Nil),
            Expr::Ident(name, line) => {
                environment::get(env, name).map_err(|e| format!("line {line}: {e}"))
            }
            Expr::Assign(name, value, line) => {
                let v = self.eval(value, env)?;
                environment::assign(env, name, v.clone())
                    .map_err(|e| format!("line {line}: {e}"))?;
                Ok(v)
            }
            Expr::Unary(op, rhs, line) => {
                let v = self.eval(rhs, env)?;
                eval_unary(*op, v, *line)
            }
            Expr::Logical(lhs, op, rhs) => {
                let l = self.eval(lhs, env)?;
                match op {
                    LogicalOp::And => {
                        if !l.truthy() {
                            Ok(l)
                        } else {
                            self.eval(rhs, env)
                        }
                    }
                    LogicalOp::Or => {
                        if l.truthy() {
                            Ok(l)
                        } else {
                            self.eval(rhs, env)
                        }
                    }
                }
            }
            Expr::Binary(lhs, op, rhs, line) => {
                let l = self.eval(lhs, env)?;
                let r = self.eval(rhs, env)?;
                eval_binary(*op, l, r, *line)
            }
            Expr::FnExpr(params, body) => Ok(Value::Function(Rc::new(Function {
                name: None,
                params: params.clone(),
                body: Rc::new(body.clone()),
                closure: Rc::clone(env),
            }))),
            Expr::Call(callee, args, line) => {
                let callee_val = self.eval(callee, env)?;
                let mut arg_vals = Vec::with_capacity(args.len());
                for a in args {
                    arg_vals.push(self.eval(a, env)?);
                }
                self.call(callee_val, arg_vals, *line)
            }
        }
    }

    fn call(&mut self, callee: Value, args: Vec<Value>, line: usize) -> Result<Value, String> {
        match callee {
            Value::Builtin(_, f) => f(&args).map_err(|e| format!("line {line}: {e}")),
            Value::Function(func) => {
                if args.len() != func.params.len() {
                    return Err(format!(
                        "line {line}: expected {} argument(s), got {}",
                        func.params.len(),
                        args.len()
                    ));
                }
                let call_env = environment::child(&func.closure);
                for (param, arg) in func.params.iter().zip(args) {
                    environment::define(&call_env, param, arg);
                }
                match self.exec_block(&func.body, &call_env)? {
                    Flow::Normal => Ok(Value::Nil),
                    Flow::Return(v) => Ok(v),
                }
            }
            other => Err(format!(
                "line {line}: '{}' is not callable",
                other.type_name()
            )),
        }
    }
}

pub(crate) fn eval_unary(op: UnOp, v: Value, line: usize) -> Result<Value, String> {
    match (op, &v) {
        (UnOp::Neg, Value::Number(n)) => Ok(Value::Number(-n)),
        (UnOp::Neg, other) => Err(format!("line {line}: cannot negate {}", other.type_name())),
        (UnOp::Not, _) => Ok(Value::Bool(!v.truthy())),
    }
}

pub(crate) fn eval_binary(op: BinOp, l: Value, r: Value, line: usize) -> Result<Value, String> {
    use Value::*;
    match op {
        BinOp::Add => match (&l, &r) {
            (Number(a), Number(b)) => Ok(Number(a + b)),
            (Str(_), _) | (_, Str(_)) => Ok(Str(Rc::new(format!("{l}{r}")))),
            _ => Err(format!(
                "line {line}: cannot add {} and {}",
                l.type_name(),
                r.type_name()
            )),
        },
        BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
            let (Number(a), Number(b)) = (&l, &r) else {
                return Err(format!(
                    "line {line}: cannot apply arithmetic to {} and {}",
                    l.type_name(),
                    r.type_name()
                ));
            };
            match op {
                BinOp::Sub => Ok(Number(a - b)),
                BinOp::Mul => Ok(Number(a * b)),
                BinOp::Div => {
                    if *b == 0.0 {
                        Err(format!("line {line}: division by zero"))
                    } else {
                        Ok(Number(a / b))
                    }
                }
                BinOp::Mod => {
                    if *b == 0.0 {
                        Err(format!("line {line}: division by zero"))
                    } else {
                        Ok(Number(a % b))
                    }
                }
                _ => unreachable!(),
            }
        }
        BinOp::Eq => Ok(Bool(l == r)),
        BinOp::NotEq => Ok(Bool(l != r)),
        BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq => {
            let (Number(a), Number(b)) = (&l, &r) else {
                return Err(format!(
                    "line {line}: cannot compare {} and {}",
                    l.type_name(),
                    r.type_name()
                ));
            };
            let result = match op {
                BinOp::Lt => a < b,
                BinOp::LtEq => a <= b,
                BinOp::Gt => a > b,
                BinOp::GtEq => a >= b,
                _ => unreachable!(),
            };
            Ok(Bool(result))
        }
    }
}

fn register_builtins(env: &Env, out: Rc<RefCell<dyn Write>>) {
    environment::define(
        env,
        "print",
        Value::Builtin(
            "print",
            Rc::new(move |args| {
                let rendered: Vec<String> = args.iter().map(|v| v.to_string()).collect();
                let _ = writeln!(out.borrow_mut(), "{}", rendered.join(" "));
                Ok(Value::Nil)
            }),
        ),
    );
    environment::define(
        env,
        "len",
        Value::Builtin(
            "len",
            Rc::new(|args| match args {
                [Value::Str(s)] => Ok(Value::Number(s.chars().count() as f64)),
                [other] => Err(format!("len: cannot measure {}", other.type_name())),
                _ => Err("len: expected exactly 1 argument".to_string()),
            }),
        ),
    );
    environment::define(
        env,
        "str",
        Value::Builtin(
            "str",
            Rc::new(|args| match args {
                [v] => Ok(Value::Str(Rc::new(v.to_string()))),
                _ => Err("str: expected exactly 1 argument".to_string()),
            }),
        ),
    );
}
