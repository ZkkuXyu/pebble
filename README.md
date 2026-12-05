# pebble

A tiny scripting language with two execution backends — a tree-walking
interpreter and a bytecode VM — and a REPL, written in Rust.

## Why this exists

Most things you build are tools *for* something — a reading list, a game.
A language is a tool for building tools, which made it the most honest answer
to "if you could build anything, what would you build": a small, self-
contained system where you control every rule, from how a number is written
down to how a closure captures its environment.

pebble isn't trying to be fast, general-purpose, or novel. It's a complete,
working example of the pieces every language is made of, kept small enough
to read start to finish in one sitting — including both the easy way to run
it and the fast way:

1. **Lexer** (`src/lexer.rs`) — turns source text into tokens.
2. **Parser** (`src/parser.rs`) — turns tokens into an AST (`src/ast.rs`),
   via recursive descent with the usual precedence climbing for expressions.
3. **Interpreter** (`src/interpreter.rs`) — walks the AST directly and
   evaluates it. Variables go through a chain of scopes
   (`src/environment.rs`) that makes shadowing and closures work.
4. **Compiler** (`src/compiler.rs`) — an alternative to the interpreter:
   compiles the same AST into bytecode (`src/chunk.rs`), resolving every
   variable reference at compile time into a local stack slot, a captured
   upvalue, or a global name.
5. **VM** (`src/vm.rs`) — a stack-based virtual machine that executes that
   bytecode. Pass `--vm` to use it instead of the tree-walker (see Usage).

The two backends are kept deliberately side by side, not because pebble
needs to be fast, but because the jump from "walk the tree" to "compile to
bytecode and run that" is the next thing worth seeing once the first one
works — `examples/bench.rs` shows the difference on a recursive benchmark.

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
cargo run                       # REPL on the tree-walking interpreter
cargo run -- script.pbl         # run a file on the tree-walking interpreter
cargo run -- --vm script.pbl    # run a file on the bytecode VM
cargo run -- --vm               # REPL on the bytecode VM
```

The REPL tracks brace depth, so a multi-line `fn`/`if`/`while` block typed
interactively keeps reading (`..`) until it's balanced. Both backends
support the same language and produce the same output — `--vm` only changes
how the script is executed, not what it does.

```
cargo run --release --example bench   # fib(28): tree-walker vs. VM, timed
```

## Tests

```
cargo test
```

Integration tests live in `tests/lang.rs` and exercise the language through
`run_and_capture`, which runs source against an in-memory buffer and checks
what got printed (or what error came back) — closer to testing the language
as a user would hit it than unit-testing the parser in isolation.
`tests/vm.rs` runs the same kind of cases through `run_and_capture_vm`
instead, so the two backends are proven to agree, including the trickier
closure/upvalue cases (shared mutable captures, multi-level nesting).
`tests/embed.rs` tests the embedding API below instead of the CLI/REPL path.

## Embedding

The REPL and `cargo run -- script.pbl` are one way to use pebble; the other
is as a library, letting a host program hand it small decision functions
and get `Value`s back. That's `pebble::Script`:

```rust
use pebble::Script;
use pebble::value::Value;

let mut script = Script::load("
    let decide = fn(dist) {
        if (dist < 2) { return \"attack\" }
        return \"advance\"
    }
")?;

let action = script.call("decide", vec![Value::Number(1.0)])?;
println!("{action}"); // attack
```

`Script::load` parses and runs the source once, so top-level `let`/`fn`
bindings land in globals; `call` then looks up a name and invokes it with
fresh arguments, as many times as the host wants, without re-parsing. State
a script defines (like a counter in a closure) persists across calls on the
same `Script`. See [`roguelike`](../roguelike)'s `scripted_ai.py` (via the
[`pebble-py`](../pebble-py) PyO3 bindings) for a real use: each monster
species' AI is a pebble script instead of hardcoded game logic.
