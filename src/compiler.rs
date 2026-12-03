use crate::ast::{Expr, Stmt};
use crate::chunk::{Chunk, OpCode, UpvalueSource};
use crate::value::{FunctionProto, Value};
use std::collections::HashSet;
use std::rc::Rc;

type CResult<T> = Result<T, String>;

struct Local {
    name: String,
    depth: usize,
    boxed: bool,
    initialized: bool,
}

struct FunctionFrame {
    chunk: Chunk,
    locals: Vec<Local>,
    scope_depth: usize,
    upvalues: Vec<UpvalueSource>,
    upvalue_names: Vec<String>,
    /// Names referenced by some nested `fn` expression anywhere in this
    /// function's body — computed once, up front, so every `let`/parameter
    /// can decide at the point it's declared whether it needs to be boxed.
    captured_names: HashSet<String>,
    last_line: usize,
}

impl FunctionFrame {
    fn new(captured_names: HashSet<String>) -> Self {
        FunctionFrame {
            chunk: Chunk::default(),
            locals: Vec::new(),
            scope_depth: 0,
            upvalues: Vec::new(),
            upvalue_names: Vec::new(),
            captured_names,
            last_line: 1,
        }
    }
}

enum Resolved {
    Local(u16, bool),
    Upvalue(u16),
    Global,
}

pub struct Compiler {
    frames: Vec<FunctionFrame>,
}

pub fn compile(program: &[Stmt]) -> CResult<Rc<FunctionProto>> {
    let mut c = Compiler {
        frames: vec![FunctionFrame::new(collect_captured(program))],
    };
    c.compile_stmts(program)?;
    c.emit(OpCode::Nil);
    c.emit(OpCode::Return);
    let frame = c.frames.pop().unwrap();
    Ok(Rc::new(FunctionProto {
        name: None,
        arity: 0,
        chunk: frame.chunk,
    }))
}

impl Compiler {
    fn current(&self) -> &FunctionFrame {
        self.frames.last().unwrap()
    }

    fn current_mut(&mut self) -> &mut FunctionFrame {
        self.frames.last_mut().unwrap()
    }

    fn set_line(&mut self, line: usize) {
        self.current_mut().last_line = line;
    }

    fn emit(&mut self, op: OpCode) -> usize {
        let line = self.current().last_line;
        self.current_mut().chunk.emit(op, line)
    }

    fn here(&self) -> usize {
        self.current().chunk.code.len()
    }

    fn patch_jump_to_here(&mut self, at: usize) {
        let here = self.here();
        self.current_mut().chunk.patch_jump(at, here);
    }

    fn string_constant(&mut self, name: &str) -> u16 {
        self.current_mut()
            .chunk
            .add_constant(Value::Str(Rc::new(name.to_string())))
    }

    fn is_global_scope(&self) -> bool {
        self.frames.len() == 1 && self.current().scope_depth == 0
    }

    fn begin_scope(&mut self) {
        self.current_mut().scope_depth += 1;
    }

    fn end_scope(&mut self) {
        self.current_mut().scope_depth -= 1;
        let depth = self.current().scope_depth;
        while let Some(local) = self.current().locals.last() {
            if local.depth > depth {
                self.current_mut().locals.pop();
                self.emit(OpCode::Pop);
            } else {
                break;
            }
        }
    }

    fn declare_local(&mut self, name: &str) -> usize {
        let boxed = self.current().captured_names.contains(name);
        let depth = self.current().scope_depth;
        self.current_mut().locals.push(Local {
            name: name.to_string(),
            depth,
            boxed,
            initialized: false,
        });
        self.current().locals.len() - 1
    }

    fn mark_initialized(&mut self) {
        let last = self.current_mut().locals.last_mut().unwrap();
        last.initialized = true;
    }

    fn find_local(frame: &FunctionFrame, name: &str, require_initialized: bool) -> Option<(u16, bool)> {
        for (i, local) in frame.locals.iter().enumerate().rev() {
            if local.name == name {
                if require_initialized && !local.initialized {
                    continue;
                }
                return Some((i as u16, local.boxed));
            }
        }
        None
    }

    fn resolve_upvalue(frames: &mut [FunctionFrame], idx: usize, name: &str) -> Option<u16> {
        if idx == 0 {
            return None;
        }
        if let Some(i) = frames[idx].upvalue_names.iter().position(|n| n == name) {
            return Some(i as u16);
        }
        let enclosing = idx - 1;
        if let Some((slot, _boxed)) = Self::find_local(&frames[enclosing], name, false) {
            let uv_idx = frames[idx].upvalues.len() as u16;
            frames[idx].upvalues.push(UpvalueSource::Local(slot));
            frames[idx].upvalue_names.push(name.to_string());
            return Some(uv_idx);
        }
        if let Some(parent_uv) = Self::resolve_upvalue(frames, enclosing, name) {
            let uv_idx = frames[idx].upvalues.len() as u16;
            frames[idx].upvalues.push(UpvalueSource::Upvalue(parent_uv));
            frames[idx].upvalue_names.push(name.to_string());
            return Some(uv_idx);
        }
        None
    }

    fn resolve_name(&mut self, name: &str) -> Resolved {
        let last = self.frames.len() - 1;
        if let Some((slot, boxed)) = Self::find_local(&self.frames[last], name, true) {
            return Resolved::Local(slot, boxed);
        }
        if let Some(uv) = Self::resolve_upvalue(&mut self.frames, last, name) {
            return Resolved::Upvalue(uv);
        }
        Resolved::Global
    }

    fn compile_stmts(&mut self, stmts: &[Stmt]) -> CResult<()> {
        for s in stmts {
            self.compile_stmt(s)?;
        }
        Ok(())
    }

    fn compile_stmt(&mut self, stmt: &Stmt) -> CResult<()> {
        match stmt {
            Stmt::Let(name, expr) => {
                if self.is_global_scope() {
                    self.compile_expr(expr)?;
                    let idx = self.string_constant(name);
                    self.emit(OpCode::DefineGlobal(idx));
                } else {
                    self.declare_local(name);
                    self.compile_expr(expr)?;
                    if self.current().captured_names.contains(name.as_str()) {
                        self.emit(OpCode::Box);
                    }
                    self.mark_initialized();
                }
                Ok(())
            }
            Stmt::Expr(expr) => {
                self.compile_expr(expr)?;
                self.emit(OpCode::Pop);
                Ok(())
            }
            Stmt::Block(body) => {
                self.begin_scope();
                self.compile_stmts(body)?;
                self.end_scope();
                Ok(())
            }
            Stmt::If(cond, then_branch, else_branch) => {
                self.compile_expr(cond)?;
                let else_jump = self.emit(OpCode::JumpIfFalse(usize::MAX));
                self.emit(OpCode::Pop);
                self.begin_scope();
                self.compile_stmts(then_branch)?;
                self.end_scope();
                let end_jump = self.emit(OpCode::Jump(usize::MAX));
                self.patch_jump_to_here(else_jump);
                self.emit(OpCode::Pop);
                if let Some(else_branch) = else_branch {
                    self.begin_scope();
                    self.compile_stmts(else_branch)?;
                    self.end_scope();
                }
                self.patch_jump_to_here(end_jump);
                Ok(())
            }
            Stmt::While(cond, body) => {
                let loop_start = self.here();
                self.compile_expr(cond)?;
                let exit_jump = self.emit(OpCode::JumpIfFalse(usize::MAX));
                self.emit(OpCode::Pop);
                self.begin_scope();
                self.compile_stmts(body)?;
                self.end_scope();
                self.emit(OpCode::Jump(loop_start));
                self.patch_jump_to_here(exit_jump);
                self.emit(OpCode::Pop);
                Ok(())
            }
            Stmt::Return(expr, line) => {
                self.set_line(*line);
                match expr {
                    Some(e) => self.compile_expr(e)?,
                    None => {
                        self.emit(OpCode::Nil);
                    }
                }
                self.emit(OpCode::Return);
                Ok(())
            }
        }
    }

    fn compile_expr(&mut self, expr: &Expr) -> CResult<()> {
        match expr {
            Expr::Number(n) => {
                let idx = self.current_mut().chunk.add_constant(Value::Number(*n));
                self.emit(OpCode::Constant(idx));
            }
            Expr::Str(s) => {
                let idx = self
                    .current_mut()
                    .chunk
                    .add_constant(Value::Str(Rc::new(s.clone())));
                self.emit(OpCode::Constant(idx));
            }
            Expr::Bool(true) => {
                self.emit(OpCode::True);
            }
            Expr::Bool(false) => {
                self.emit(OpCode::False);
            }
            Expr::Nil => {
                self.emit(OpCode::Nil);
            }
            Expr::Ident(name, line) => {
                self.set_line(*line);
                match self.resolve_name(name) {
                    Resolved::Local(slot, false) => self.emit(OpCode::GetLocal(slot)),
                    Resolved::Local(slot, true) => self.emit(OpCode::GetBoxedLocal(slot)),
                    Resolved::Upvalue(idx) => self.emit(OpCode::GetUpvalue(idx)),
                    Resolved::Global => {
                        let idx = self.string_constant(name);
                        self.emit(OpCode::GetGlobal(idx))
                    }
                };
            }
            Expr::Assign(name, value, line) => {
                self.compile_expr(value)?;
                self.set_line(*line);
                match self.resolve_name(name) {
                    Resolved::Local(slot, false) => self.emit(OpCode::SetLocal(slot)),
                    Resolved::Local(slot, true) => self.emit(OpCode::SetBoxedLocal(slot)),
                    Resolved::Upvalue(idx) => self.emit(OpCode::SetUpvalue(idx)),
                    Resolved::Global => {
                        let idx = self.string_constant(name);
                        self.emit(OpCode::SetGlobal(idx))
                    }
                };
            }
            Expr::Unary(op, rhs, line) => {
                self.compile_expr(rhs)?;
                self.set_line(*line);
                self.emit(OpCode::Unary(*op));
            }
            Expr::Logical(lhs, op, rhs) => {
                use crate::ast::LogicalOp;
                self.compile_expr(lhs)?;
                let end_jump = match op {
                    LogicalOp::And => self.emit(OpCode::JumpIfFalse(usize::MAX)),
                    LogicalOp::Or => self.emit(OpCode::JumpIfTrue(usize::MAX)),
                };
                self.emit(OpCode::Pop);
                self.compile_expr(rhs)?;
                self.patch_jump_to_here(end_jump);
            }
            Expr::Binary(lhs, op, rhs, line) => {
                self.compile_expr(lhs)?;
                self.compile_expr(rhs)?;
                self.set_line(*line);
                self.emit(OpCode::Binary(*op));
            }
            Expr::Call(callee, args, line) => {
                self.compile_expr(callee)?;
                for a in args {
                    self.compile_expr(a)?;
                }
                if args.len() > u8::MAX as usize {
                    return Err(format!("line {line}: too many arguments"));
                }
                self.set_line(*line);
                self.emit(OpCode::Call(args.len() as u8));
            }
            Expr::FnExpr(params, body) => {
                let (idx, upvalues) = self.compile_function(None, params, body)?;
                self.emit(OpCode::Closure(idx, upvalues));
            }
        }
        Ok(())
    }

    fn compile_function(
        &mut self,
        name: Option<String>,
        params: &[String],
        body: &[Stmt],
    ) -> CResult<(u16, Vec<UpvalueSource>)> {
        let captured = collect_captured(body);
        self.frames.push(FunctionFrame::new(captured));

        for p in params {
            self.declare_local(p);
            self.mark_initialized();
            if self.current().captured_names.contains(p.as_str()) {
                let slot = (self.current().locals.len() - 1) as u16;
                self.emit(OpCode::BoxLocal(slot));
            }
        }

        self.compile_stmts(body)?;
        self.emit(OpCode::Nil);
        self.emit(OpCode::Return);

        let frame = self.frames.pop().unwrap();
        let proto = Rc::new(FunctionProto {
            name,
            arity: params.len(),
            chunk: frame.chunk,
        });
        let idx = self.current_mut().chunk.add_constant(Value::Proto(proto));
        Ok((idx, frame.upvalues))
    }
}

/// Every name referenced inside any `fn` expression nested anywhere in
/// `body` (at any depth) — these are the names that, if they resolve to a
/// local of the function `body` belongs to, must be boxed so the capturing
/// closure can share mutable storage with the defining scope.
fn collect_captured(body: &[Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    for s in body {
        walk_stmt(s, false, &mut out);
    }
    out
}

fn walk_stmt(stmt: &Stmt, recording: bool, out: &mut HashSet<String>) {
    match stmt {
        Stmt::Let(_, e) => walk_expr(e, recording, out),
        Stmt::Expr(e) => walk_expr(e, recording, out),
        Stmt::Block(b) => {
            for s in b {
                walk_stmt(s, recording, out);
            }
        }
        Stmt::If(c, t, e) => {
            walk_expr(c, recording, out);
            for s in t {
                walk_stmt(s, recording, out);
            }
            if let Some(e) = e {
                for s in e {
                    walk_stmt(s, recording, out);
                }
            }
        }
        Stmt::While(c, b) => {
            walk_expr(c, recording, out);
            for s in b {
                walk_stmt(s, recording, out);
            }
        }
        Stmt::Return(e, _) => {
            if let Some(e) = e {
                walk_expr(e, recording, out);
            }
        }
    }
}

fn walk_expr(expr: &Expr, recording: bool, out: &mut HashSet<String>) {
    match expr {
        Expr::Ident(name, _) => {
            if recording {
                out.insert(name.clone());
            }
        }
        Expr::Assign(name, v, _) => {
            if recording {
                out.insert(name.clone());
            }
            walk_expr(v, recording, out);
        }
        Expr::Unary(_, v, _) => walk_expr(v, recording, out),
        Expr::Binary(l, _, r, _) => {
            walk_expr(l, recording, out);
            walk_expr(r, recording, out);
        }
        Expr::Logical(l, _, r) => {
            walk_expr(l, recording, out);
            walk_expr(r, recording, out);
        }
        Expr::Call(callee, args, _) => {
            walk_expr(callee, recording, out);
            for a in args {
                walk_expr(a, recording, out);
            }
        }
        Expr::FnExpr(_, b) => {
            for s in b {
                walk_stmt(s, true, out);
            }
        }
        Expr::Number(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Nil => {}
    }
}
