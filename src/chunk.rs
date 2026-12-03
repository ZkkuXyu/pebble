use crate::ast::{BinOp, UnOp};
use crate::value::Value;

/// Where a closure's upvalue comes from, resolved at compile time.
#[derive(Debug, Clone, Copy)]
pub enum UpvalueSource {
    /// Slot `n` of the *immediately* enclosing function's locals (which must
    /// already be a boxed/captured local there).
    Local(u16),
    /// Upvalue `n` of the immediately enclosing function's own closure —
    /// used when a variable is captured through two or more levels of
    /// nested functions.
    Upvalue(u16),
}

#[derive(Debug, Clone)]
pub enum OpCode {
    Constant(u16),
    Nil,
    True,
    False,
    Pop,

    GetLocal(u16),
    SetLocal(u16),
    GetBoxedLocal(u16),
    SetBoxedLocal(u16),
    /// Wraps the value on top of the stack in a `Value::Cell`, in place.
    Box,
    /// Wraps the value already sitting at local slot `n` in a `Value::Cell`,
    /// in place. Used for parameters that are captured by a nested closure.
    BoxLocal(u16),

    GetGlobal(u16),
    SetGlobal(u16),
    DefineGlobal(u16),

    GetUpvalue(u16),
    SetUpvalue(u16),

    Binary(BinOp),
    Unary(UnOp),

    /// Absolute instruction index to jump to.
    Jump(usize),
    /// Peeks (does not pop) the top of stack; jumps if it's falsy.
    JumpIfFalse(usize),
    /// Peeks (does not pop) the top of stack; jumps if it's truthy.
    JumpIfTrue(usize),

    /// Constant-pool index of a `Value::Proto`, plus how to build each of
    /// its upvalues from the *current* frame.
    Closure(u16, Vec<UpvalueSource>),
    Call(u8),
    Return,
}

#[derive(Default)]
pub struct Chunk {
    pub code: Vec<OpCode>,
    pub lines: Vec<usize>,
    pub constants: Vec<Value>,
}

impl Chunk {
    pub fn emit(&mut self, op: OpCode, line: usize) -> usize {
        self.code.push(op);
        self.lines.push(line);
        self.code.len() - 1
    }

    pub fn add_constant(&mut self, value: Value) -> u16 {
        self.constants.push(value);
        (self.constants.len() - 1) as u16
    }

    pub fn patch_jump(&mut self, at: usize, target: usize) {
        match &mut self.code[at] {
            OpCode::Jump(t) | OpCode::JumpIfFalse(t) | OpCode::JumpIfTrue(t) => *t = target,
            other => panic!("patch_jump: instruction at {at} is not a jump: {other:?}"),
        }
    }
}
