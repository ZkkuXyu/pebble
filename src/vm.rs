use crate::chunk::{OpCode, UpvalueSource};
use crate::interpreter::{eval_binary, eval_unary};
use crate::value::{Closure, FunctionProto, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::rc::Rc;

struct CallFrame {
    closure: Rc<Closure>,
    ip: usize,
    base: usize,
}

pub struct Vm {
    stack: Vec<Value>,
    frames: Vec<CallFrame>,
    globals: HashMap<String, Value>,
    #[allow(dead_code)]
    out: Rc<RefCell<dyn Write>>,
}

impl Vm {
    pub fn new(out: Rc<RefCell<dyn Write>>) -> Self {
        let mut globals = HashMap::new();
        register_builtins(&mut globals, Rc::clone(&out));
        Vm {
            stack: Vec::new(),
            frames: Vec::new(),
            globals,
            out,
        }
    }

    pub fn run(&mut self, proto: Rc<FunctionProto>) -> Result<(), String> {
        let closure = Rc::new(Closure {
            proto,
            upvalues: Vec::new(),
        });
        let base = self.stack.len();
        self.stack.push(Value::Closure(Rc::clone(&closure)));
        self.frames.push(CallFrame {
            closure,
            ip: 0,
            base,
        });
        self.execute()
    }

    fn frame(&self) -> &CallFrame {
        self.frames.last().unwrap()
    }

    fn frame_mut(&mut self) -> &mut CallFrame {
        self.frames.last_mut().unwrap()
    }

    fn slot(&self, local: u16) -> usize {
        self.frame().base + 1 + local as usize
    }

    fn const_at(&self, idx: u16) -> Value {
        self.frame().closure.proto.chunk.constants[idx as usize].clone()
    }

    fn global_name(&self, idx: u16) -> String {
        match self.const_at(idx) {
            Value::Str(s) => (*s).clone(),
            other => unreachable!("global name constant is not a string: {:?}", other.type_name()),
        }
    }

    fn execute(&mut self) -> Result<(), String> {
        loop {
            let (op, line) = {
                let frame = self.frame();
                let chunk = &frame.closure.proto.chunk;
                (chunk.code[frame.ip].clone(), chunk.lines[frame.ip])
            };
            self.frame_mut().ip += 1;

            match op {
                OpCode::Constant(idx) => {
                    let v = self.const_at(idx);
                    self.stack.push(v);
                }
                OpCode::Nil => self.stack.push(Value::Nil),
                OpCode::True => self.stack.push(Value::Bool(true)),
                OpCode::False => self.stack.push(Value::Bool(false)),
                OpCode::Pop => {
                    self.stack.pop();
                }

                OpCode::GetLocal(local) => {
                    let pos = self.slot(local);
                    self.stack.push(self.stack[pos].clone());
                }
                OpCode::SetLocal(local) => {
                    let pos = self.slot(local);
                    self.stack[pos] = self.stack.last().unwrap().clone();
                }
                OpCode::GetBoxedLocal(local) => {
                    let pos = self.slot(local);
                    let v = match &self.stack[pos] {
                        Value::Cell(cell) => cell.borrow().clone(),
                        other => unreachable!("boxed local slot without cell: {:?}", other.type_name()),
                    };
                    self.stack.push(v);
                }
                OpCode::SetBoxedLocal(local) => {
                    let pos = self.slot(local);
                    let v = self.stack.last().unwrap().clone();
                    match &self.stack[pos] {
                        Value::Cell(cell) => *cell.borrow_mut() = v,
                        other => unreachable!("boxed local slot without cell: {:?}", other.type_name()),
                    }
                }
                OpCode::Box => {
                    let v = self.stack.pop().unwrap();
                    self.stack.push(Value::Cell(Rc::new(RefCell::new(v))));
                }
                OpCode::BoxLocal(local) => {
                    let pos = self.slot(local);
                    let v = self.stack[pos].clone();
                    self.stack[pos] = Value::Cell(Rc::new(RefCell::new(v)));
                }

                OpCode::GetGlobal(idx) => {
                    let name = self.global_name(idx);
                    match self.globals.get(&name) {
                        Some(v) => self.stack.push(v.clone()),
                        None => return Err(format!("line {line}: undefined variable '{name}'")),
                    }
                }
                OpCode::SetGlobal(idx) => {
                    let name = self.global_name(idx);
                    if !self.globals.contains_key(&name) {
                        return Err(format!("line {line}: undefined variable '{name}'"));
                    }
                    let v = self.stack.last().unwrap().clone();
                    self.globals.insert(name, v);
                }
                OpCode::DefineGlobal(idx) => {
                    let name = self.global_name(idx);
                    let v = self.stack.pop().unwrap();
                    self.globals.insert(name, v);
                }

                OpCode::GetUpvalue(idx) => {
                    let v = self.frame().closure.upvalues[idx as usize].borrow().clone();
                    self.stack.push(v);
                }
                OpCode::SetUpvalue(idx) => {
                    let v = self.stack.last().unwrap().clone();
                    *self.frame().closure.upvalues[idx as usize].borrow_mut() = v;
                }

                OpCode::Binary(op) => {
                    let r = self.stack.pop().unwrap();
                    let l = self.stack.pop().unwrap();
                    self.stack.push(eval_binary(op, l, r, line)?);
                }
                OpCode::Unary(op) => {
                    let v = self.stack.pop().unwrap();
                    self.stack.push(eval_unary(op, v, line)?);
                }

                OpCode::Jump(target) => self.frame_mut().ip = target,
                OpCode::JumpIfFalse(target) => {
                    if !self.stack.last().unwrap().truthy() {
                        self.frame_mut().ip = target;
                    }
                }
                OpCode::JumpIfTrue(target) => {
                    if self.stack.last().unwrap().truthy() {
                        self.frame_mut().ip = target;
                    }
                }

                OpCode::Closure(idx, upvalue_sources) => {
                    let proto = match self.const_at(idx) {
                        Value::Proto(p) => p,
                        other => unreachable!("closure constant is not a proto: {:?}", other.type_name()),
                    };
                    let mut upvalues = Vec::with_capacity(upvalue_sources.len());
                    for src in &upvalue_sources {
                        upvalues.push(match *src {
                            UpvalueSource::Local(local) => {
                                let pos = self.slot(local);
                                match &self.stack[pos] {
                                    Value::Cell(cell) => Rc::clone(cell),
                                    other => unreachable!(
                                        "captured local not boxed: {:?}",
                                        other.type_name()
                                    ),
                                }
                            }
                            UpvalueSource::Upvalue(idx) => {
                                Rc::clone(&self.frame().closure.upvalues[idx as usize])
                            }
                        });
                    }
                    self.stack.push(Value::Closure(Rc::new(Closure { proto, upvalues })));
                }

                OpCode::Call(argc) => self.call_value(argc as usize, line)?,
                OpCode::Return => {
                    let result = self.stack.pop().unwrap();
                    let frame = self.frames.pop().unwrap();
                    self.stack.truncate(frame.base);
                    self.stack.push(result);
                    if self.frames.is_empty() {
                        return Ok(());
                    }
                }
            }
        }
    }

    fn call_value(&mut self, argc: usize, line: usize) -> Result<(), String> {
        let base = self.stack.len() - argc - 1;
        let callee = self.stack[base].clone();
        match callee {
            Value::Closure(closure) => {
                if argc != closure.proto.arity {
                    return Err(format!(
                        "line {line}: expected {} argument(s), got {argc}",
                        closure.proto.arity
                    ));
                }
                self.frames.push(CallFrame {
                    closure,
                    ip: 0,
                    base,
                });
                Ok(())
            }
            Value::Builtin(_, f) => {
                let args: Vec<Value> = self.stack[base + 1..].to_vec();
                let result = f(&args).map_err(|e| format!("line {line}: {e}"))?;
                self.stack.truncate(base);
                self.stack.push(result);
                Ok(())
            }
            other => Err(format!(
                "line {line}: '{}' is not callable",
                other.type_name()
            )),
        }
    }
}

fn register_builtins(globals: &mut HashMap<String, Value>, out: Rc<RefCell<dyn Write>>) {
    globals.insert(
        "print".to_string(),
        Value::Builtin(
            "print",
            Rc::new(move |args| {
                let rendered: Vec<String> = args.iter().map(|v| v.to_string()).collect();
                let _ = writeln!(out.borrow_mut(), "{}", rendered.join(" "));
                Ok(Value::Nil)
            }),
        ),
    );
    globals.insert(
        "len".to_string(),
        Value::Builtin(
            "len",
            Rc::new(|args| match args {
                [Value::Str(s)] => Ok(Value::Number(s.chars().count() as f64)),
                [other] => Err(format!("len: cannot measure {}", other.type_name())),
                _ => Err("len: expected exactly 1 argument".to_string()),
            }),
        ),
    );
    globals.insert(
        "str".to_string(),
        Value::Builtin(
            "str",
            Rc::new(|args| match args {
                [v] => Ok(Value::Str(Rc::new(v.to_string()))),
                _ => Err("str: expected exactly 1 argument".to_string()),
            }),
        ),
    );
}
