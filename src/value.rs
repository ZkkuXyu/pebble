use crate::ast::Stmt;
use crate::chunk::Chunk;
use crate::environment::Env;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub type BuiltinFn = Rc<dyn Fn(&[Value]) -> Result<Value, String>>;

#[derive(Clone)]
pub struct Function {
    pub name: Option<String>,
    pub params: Vec<String>,
    pub body: Rc<Vec<Stmt>>,
    pub closure: Env,
}

/// A compiled function template: produced once by the VM's compiler, shared
/// (via `Rc`) by every closure made from the same `fn` expression.
pub struct FunctionProto {
    pub name: Option<String>,
    pub arity: usize,
    pub chunk: Chunk,
}

/// A runtime closure: a `FunctionProto` plus the upvalues it captured at the
/// moment it was created.
pub struct Closure {
    pub proto: Rc<FunctionProto>,
    pub upvalues: Vec<Rc<RefCell<Value>>>,
}

#[derive(Clone)]
pub enum Value {
    Number(f64),
    Str(Rc<String>),
    Bool(bool),
    Nil,
    Function(Rc<Function>),
    Builtin(&'static str, BuiltinFn),
    /// VM runtime closure.
    Closure(Rc<Closure>),
    /// VM compile-time function template; lives only in a chunk's constant
    /// pool until `OpCode::Closure` turns it into a `Value::Closure`.
    Proto(Rc<FunctionProto>),
    /// VM-internal: a boxed local captured by a nested closure. Never
    /// produced or consumed by anything but the compiler's own opcodes.
    Cell(Rc<RefCell<Value>>),
}

impl Value {
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Bool(false) | Value::Nil)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::Str(_) => "string",
            Value::Bool(_) => "bool",
            Value::Nil => "nil",
            Value::Function(_) => "function",
            Value::Builtin(..) => "builtin",
            Value::Closure(_) => "function",
            Value::Proto(_) => "proto",
            Value::Cell(c) => c.borrow().type_name(),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{n}")
                }
            }
            Value::Str(s) => write!(f, "{s}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Nil => write!(f, "nil"),
            Value::Function(func) => match &func.name {
                Some(name) => write!(f, "<fn {name}>"),
                None => write!(f, "<fn anonymous>"),
            },
            Value::Builtin(name, _) => write!(f, "<builtin {name}>"),
            Value::Closure(closure) => match &closure.proto.name {
                Some(name) => write!(f, "<fn {name}>"),
                None => write!(f, "<fn anonymous>"),
            },
            Value::Proto(_) => write!(f, "<proto>"),
            Value::Cell(c) => write!(f, "{}", c.borrow()),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            _ => false,
        }
    }
}
