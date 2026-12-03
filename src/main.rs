use pebble::interpreter::Interpreter;
use pebble::{lexer, parser};
use std::cell::RefCell;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::process;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.len() {
        1 => repl(),
        2 => run_file(&args[1]),
        _ => {
            eprintln!("usage: pebble [script.pbl]");
            process::exit(64);
        }
    }
}

fn run_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("pebble: cannot read '{path}': {e}");
            process::exit(66);
        }
    };
    let stdout: Rc<RefCell<dyn Write>> = Rc::new(RefCell::new(io::stdout()));
    if let Err(e) = pebble::run_source(&source, stdout) {
        eprintln!("pebble: {e}");
        process::exit(70);
    }
}

fn repl() {
    println!("pebble 0.1.0 -- a small stone of a language");
    println!("type expressions or statements; an empty line with unbalanced braces keeps reading");
    println!("ctrl-d to exit");

    let stdin = io::stdin();
    let stdout: Rc<RefCell<dyn Write>> = Rc::new(RefCell::new(io::stdout()));
    let mut interpreter = Interpreter::new(Rc::clone(&stdout));

    loop {
        let mut buffer = String::new();
        let mut depth: i32 = 0;
        let mut first = true;

        loop {
            print!("{}", if first { "> " } else { ".. " });
            io::stdout().flush().ok();

            let mut line = String::new();
            let bytes_read = match stdin.read_line(&mut line) {
                Ok(n) => n,
                Err(_) => return,
            };
            if bytes_read == 0 {
                if buffer.trim().is_empty() {
                    println!();
                    return;
                }
                break;
            }

            depth += brace_delta(&line);
            buffer.push_str(&line);
            first = false;

            if depth <= 0 {
                break;
            }
        }

        let trimmed = buffer.trim();
        if trimmed.is_empty() {
            continue;
        }

        match eval_line(&buffer, &mut interpreter) {
            Ok(()) => {}
            Err(e) => println!("error: {e}"),
        }
    }
}

fn brace_delta(line: &str) -> i32 {
    let mut delta = 0;
    let mut in_string = false;
    for c in line.chars() {
        match c {
            '"' => in_string = !in_string,
            '#' if !in_string => break,
            '{' if !in_string => delta += 1,
            '}' if !in_string => delta -= 1,
            _ => {}
        }
    }
    delta
}

fn eval_line(source: &str, interpreter: &mut Interpreter) -> Result<(), String> {
    let tokens = lexer::Lexer::new(source).tokenize()?;
    let program = parser::Parser::new(tokens).parse_program()?;
    interpreter.run(&program)
}
