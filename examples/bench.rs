//! Runs the same recursive workload on both backends and prints how long
//! each took, as a rough before/after comparison between the tree-walking
//! interpreter and the bytecode VM.
//!
//! `cargo run --release --example bench`

use std::cell::RefCell;
use std::io::sink;
use std::rc::Rc;
use std::time::Instant;

const SOURCE: &str = r#"
let fib = fn(n) {
    if (n < 2) {
        return n
    }
    return fib(n - 1) + fib(n - 2)
}
print(fib(28))
"#;

fn main() {
    let sink: Rc<RefCell<dyn std::io::Write>> = Rc::new(RefCell::new(sink()));

    let start = Instant::now();
    pebble::run_source(SOURCE, Rc::clone(&sink)).expect("tree-walker run failed");
    let tree_walker = start.elapsed();

    let start = Instant::now();
    pebble::run_source_vm(SOURCE, Rc::clone(&sink)).expect("vm run failed");
    let vm = start.elapsed();

    println!("fib(28), recursive:");
    println!("  tree-walking interpreter: {tree_walker:?}");
    println!("  bytecode VM:              {vm:?}");
    if vm.as_secs_f64() > 0.0 {
        println!(
            "  VM is {:.1}x faster",
            tree_walker.as_secs_f64() / vm.as_secs_f64()
        );
    }
}
