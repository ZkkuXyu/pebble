pub mod ast;
pub mod environment;
pub mod interpreter;
pub mod lexer;
pub mod parser;
pub mod token;
pub mod value;

use interpreter::Interpreter;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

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
