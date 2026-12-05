pub mod ast;
pub mod chunk;
pub mod compiler;
pub mod environment;
pub mod interpreter;
pub mod lexer;
pub mod parser;
pub mod token;
pub mod value;
pub mod vm;

use interpreter::Interpreter;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use vm::Vm;

pub fn run_source(source: &str, out: Rc<RefCell<dyn Write>>) -> Result<(), String> {
    let tokens = lexer::Lexer::new(source).tokenize()?;
    let program = parser::Parser::new(tokens).parse_program()?;
    let mut interpreter = Interpreter::new(out);
    interpreter.run(&program)
}

/// Convenience for tests: runs source against an in-memory buffer and
/// returns what was printed, or the error message.
pub fn run_and_capture(source: &str) -> Result<String, String> {
    let buf: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    run_source(source, buf.clone())?;
    let bytes = buf.borrow().clone();
    Ok(String::from_utf8(bytes).unwrap())
}

/// Same as `run_source`, but compiles to bytecode and runs it on the VM
/// instead of walking the AST.
pub fn run_source_vm(source: &str, out: Rc<RefCell<dyn Write>>) -> Result<(), String> {
    let tokens = lexer::Lexer::new(source).tokenize()?;
    let program = parser::Parser::new(tokens).parse_program()?;
    let proto = compiler::compile(&program)?;
    let mut vm = Vm::new(out);
    vm.run(proto)
}

/// An embedded pebble script: parsed and run once (so its top-level `fn`
/// and `let` definitions land in globals), then callable repeatedly by
/// name without re-parsing. This is pebble's actual reason to exist outside
/// the REPL — a host program hands it small decision functions and gets
/// `Value`s back, e.g. a game calling a monster's `decide(dx, dy, hp)`
/// once per turn.
pub struct Script {
    interpreter: Interpreter,
}

impl Script {
    /// Parses and runs `source` against a discarded output sink (scripts
    /// embedded this way are pure functions; `print` still works but has
    /// nowhere useful to go) and returns the loaded script ready to call.
    pub fn load(source: &str) -> Result<Self, String> {
        let sink: Rc<RefCell<dyn Write>> = Rc::new(RefCell::new(std::io::sink()));
        Self::load_with_output(source, sink)
    }

    /// Same as `load`, but lets the host capture anything the script
    /// `print`s (e.g. into a buffer for debugging).
    pub fn load_with_output(source: &str, out: Rc<RefCell<dyn Write>>) -> Result<Self, String> {
        let tokens = lexer::Lexer::new(source).tokenize()?;
        let program = parser::Parser::new(tokens).parse_program()?;
        let mut interpreter = Interpreter::new(out);
        interpreter.run(&program)?;
        Ok(Script { interpreter })
    }

    /// Calls a top-level function the script defined, by name.
    pub fn call(&mut self, name: &str, args: Vec<value::Value>) -> Result<value::Value, String> {
        self.interpreter.call_global(name, args)
    }
}

/// VM counterpart to `run_and_capture`.
pub fn run_and_capture_vm(source: &str) -> Result<String, String> {
    let buf: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    run_source_vm(source, buf.clone())?;
    let bytes = buf.borrow().clone();
    Ok(String::from_utf8(bytes).unwrap())
}
