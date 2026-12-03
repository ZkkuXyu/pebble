use pebble::run_and_capture;

#[test]
fn arithmetic() {
    let out = run_and_capture("print(1 + 2 * 3)").unwrap();
    assert_eq!(out, "7\n");
}

#[test]
fn variables_and_reassignment() {
    let out = run_and_capture(
        r#"
        let x = 10
        x = x + 5
        print(x)
        "#,
    )
    .unwrap();
    assert_eq!(out, "15\n");
}

#[test]
fn string_concatenation() {
    let out = run_and_capture(r#"print("hello" + " " + "world")"#).unwrap();
    assert_eq!(out, "hello world\n");
}

#[test]
fn string_plus_number_coerces() {
    let out = run_and_capture(r#"print("count: " + 3)"#).unwrap();
    assert_eq!(out, "count: 3\n");
}

#[test]
fn if_else_branches() {
    let out = run_and_capture(
        r#"
        let x = 5
        if (x > 10) {
            print("big")
        } else {
            print("small")
        }
        "#,
    )
    .unwrap();
    assert_eq!(out, "small\n");
}

#[test]
fn while_loop() {
    let out = run_and_capture(
        r#"
        let i = 0
        while (i < 5) {
            print(i)
            i = i + 1
        }
        "#,
    )
    .unwrap();
    assert_eq!(out, "0\n1\n2\n3\n4\n");
}

#[test]
fn functions_and_recursion() {
    let out = run_and_capture(
        r#"
        let fact = fn(n) {
            if (n <= 1) {
                return 1
            }
            return n * fact(n - 1)
        }
        print(fact(5))
        "#,
    )
    .unwrap();
    assert_eq!(out, "120\n");
}

#[test]
fn closures_capture_environment() {
    let out = run_and_capture(
        r#"
        let make_counter = fn() {
            let count = 0
            return fn() {
                count = count + 1
                return count
            }
        }
        let counter = make_counter()
        print(counter())
        print(counter())
        print(counter())
        "#,
    )
    .unwrap();
    assert_eq!(out, "1\n2\n3\n");
}

#[test]
fn logical_and_or_short_circuit() {
    let out = run_and_capture(
        r#"
        let one = fn() { print("one"); return true }
        let two = fn() { print("two"); return true }
        if (false and one()) { print("nope") }
        if (true or two()) { print("yep") }
        "#,
    )
    .unwrap();
    assert_eq!(out, "yep\n");
}

#[test]
fn builtin_len_and_str() {
    let out = run_and_capture(
        r#"
        print(len("pebble"))
        print(str(42))
        "#,
    )
    .unwrap();
    assert_eq!(out, "6\n42\n");
}

#[test]
fn comments_are_ignored() {
    let out = run_and_capture(
        r#"
        # this is a comment
        print(1) # trailing comment
        "#,
    )
    .unwrap();
    assert_eq!(out, "1\n");
}

#[test]
fn undefined_variable_errors() {
    let err = run_and_capture("print(nope)").unwrap_err();
    assert!(err.contains("undefined variable"), "{err}");
}

#[test]
fn division_by_zero_errors() {
    let err = run_and_capture("print(1 / 0)").unwrap_err();
    assert!(err.contains("division by zero"), "{err}");
}

#[test]
fn wrong_argument_count_errors() {
    let err = run_and_capture(
        r#"
        let add = fn(a, b) { return a + b }
        add(1)
        "#,
    )
    .unwrap_err();
    assert!(err.contains("expected 2 argument"), "{err}");
}
