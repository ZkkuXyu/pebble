# pebble

A tiny scripting language with a tree-walking interpreter and a REPL, written
in Rust.

## Why this exists

Most things you build are tools *for* something — a reading list, a game.
A language is a tool for building tools, which made it the most honest answer
to "if you could build anything, what would you build": a small, self-
contained system where you control every rule, from how a number is written
down to how a closure captures its environment.

pebble isn't trying to be fast, general-purpose, or novel. It's a complete,
working example of the four pieces every language is made of, kept small
enough to read start to finish in one sitting:

1. **Lexer** (`src/lexer.rs`) — turns source text into tokens.
2. **Parser** (`src/parser.rs`) — turns tokens into an AST (`src/ast.rs`),
   via recursive descent with the usual precedence climbing for expressions.
3. **Interpreter** (`src/interpreter.rs`) — walks the AST directly and
   evaluates it, no bytecode or VM.
4. **Environment** (`src/environment.rs`) — a chain of scopes that makes
   variables, shadowing, and closures work.

## A taste of it

```
let fib = fn(n) {
    if (n < 2) {
        return n
    }
    return fib(n - 1) + fib(n - 2)
}

let i = 0
while (i < 10) {
    print(fib(i))
    i = i + 1
}

# closures capture their defining environment, not just their arguments
let make_counter = fn() {
    let count = 0
    return fn() {
        count = count + 1
        return count
    }
}
let counter = make_counter()
print(counter())  # 1
print(counter())  # 2
```

## Language at a glance

- Numbers (`f64`), strings, booleans, `nil`
- `let` bindings, assignment
- `if`/`else`, `while`
- First-class functions with closures: `fn(params) { ... }`
- `and`/`or` with short-circuit evaluation
- Builtins: `print`, `len`, `str`
- `#` line comments

What it deliberately leaves out — lists/maps, a type system, modules,
error recovery beyond "stop and report the line" — is what would turn this
from a weekend language into a real one. The scope is the point.

## Usage

```
cargo run                 # REPL — state persists across lines
cargo run -- script.pbl   # run a file
```

The REPL tracks brace depth, so a multi-line `fn`/`if`/`while` block typed
interactively keeps reading (`..`) until it's balanced.

## Tests

```
cargo test
```

Integration tests live in `tests/lang.rs` and exercise the language through
`run_and_capture`, which runs source against an in-memory buffer and checks
what got printed (or what error came back) — closer to testing the language
as a user would hit it than unit-testing the parser in isolation.
