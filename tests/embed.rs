//! Tests for `pebble::Script`, the embedding API: load a script once, then
//! call its functions repeatedly by name. This is the path host programs
//! (not the REPL/CLI) are expected to use.

use pebble::value::Value;
use pebble::Script;

fn as_number(v: Value) -> f64 {
    match v {
        Value::Number(n) => n,
        other => panic!("expected Number, got {}", other.type_name()),
    }
}

#[test]
fn calls_defined_function_with_args() {
    let mut script = Script::load("let add = fn(a, b) { return a + b }").unwrap();
    let result = script.call("add", vec![Value::Number(2.0), Value::Number(3.0)]);
    assert_eq!(as_number(result.unwrap()), 5.0);
}

#[test]
fn can_call_the_same_script_multiple_times_with_persistent_state() {
    let mut script = Script::load(
        "let count = 0
         let next = fn() {
             count = count + 1
             return count
         }",
    )
    .unwrap();
    assert_eq!(as_number(script.call("next", vec![]).unwrap()), 1.0);
    assert_eq!(as_number(script.call("next", vec![]).unwrap()), 2.0);
    assert_eq!(as_number(script.call("next", vec![]).unwrap()), 3.0);
}

#[test]
fn string_decisions_round_trip() {
    let mut script = Script::load(
        "let decide = fn(dist) {
             if (dist < 2) { return \"attack\" }
             if (dist < 8) { return \"advance\" }
             return \"wander\"
         }",
    )
    .unwrap();
    let close = script.call("decide", vec![Value::Number(1.0)]).unwrap();
    assert_eq!(close.to_string(), "attack");
    let mid = script.call("decide", vec![Value::Number(5.0)]).unwrap();
    assert_eq!(mid.to_string(), "advance");
    let far = script.call("decide", vec![Value::Number(20.0)]).unwrap();
    assert_eq!(far.to_string(), "wander");
}

#[test]
fn calling_an_undefined_function_is_a_clean_error() {
    let mut script = Script::load("let x = 1").unwrap();
    let err = script.call("missing", vec![]).unwrap_err();
    assert!(err.contains("missing"), "error should name the function: {err}");
}

#[test]
fn wrong_arity_is_a_clean_error() {
    let mut script = Script::load("let needs_two = fn(a, b) { return a + b }").unwrap();
    let err = script
        .call("needs_two", vec![Value::Number(1.0)])
        .unwrap_err();
    assert!(err.contains("expected 2"), "error should mention arity: {err}");
}

#[test]
fn parse_error_on_load_is_reported_not_panicked() {
    assert!(Script::load("let broken = fn( {").is_err());
}
