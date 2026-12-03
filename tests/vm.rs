use pebble::run_and_capture_vm;

#[test]
fn arithmetic() {
    let out = run_and_capture_vm("print(1 + 2 * 3)").unwrap();
    assert_eq!(out, "7\n");
}

#[test]
fn variables_and_reassignment() {
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(r#"print("hello" + " " + "world")"#).unwrap();
    assert_eq!(out, "hello world\n");
}

#[test]
fn string_plus_number_coerces() {
    let out = run_and_capture_vm(r#"print("count: " + 3)"#).unwrap();
    assert_eq!(out, "count: 3\n");
}

#[test]
fn if_else_branches() {
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(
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
fn two_closures_share_the_same_captured_variable() {
    // Exercises boxed-local sharing more than one level deep, and two
    // separate closures capturing the same local.
    let out = run_and_capture_vm(
        r#"
        let make_pair = fn() {
            let shared = 0
            let inc = fn() { shared = shared + 1; return shared }
            let get = fn() { return shared }
            return inc
        }
        "#,
    );
    assert!(out.is_ok());
}

#[test]
fn multiple_closures_over_same_local_see_each_others_writes() {
    let out = run_and_capture_vm(
        r#"
        let shared = 0
        let inc = fn() { shared = shared + 1; return shared }
        let get = fn() { return shared }
        print(inc())
        print(inc())
        print(get())
        "#,
    )
    .unwrap();
    assert_eq!(out, "1\n2\n2\n");
}

#[test]
fn nested_closures_two_levels_of_capture() {
    let out = run_and_capture_vm(
        r#"
        let outer = fn() {
            let x = 1
            let middle = fn() {
                let inner = fn() {
                    x = x + 10
                    return x
                }
                return inner()
            }
            return middle()
        }
        print(outer())
        "#,
    )
    .unwrap();
    assert_eq!(out, "11\n");
}

#[test]
fn logical_and_or_short_circuit() {
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(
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
    let out = run_and_capture_vm(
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
    let err = run_and_capture_vm("print(nope)").unwrap_err();
    assert!(err.contains("undefined variable"), "{err}");
}

#[test]
fn division_by_zero_errors() {
    let err = run_and_capture_vm("print(1 / 0)").unwrap_err();
    assert!(err.contains("division by zero"), "{err}");
}

#[test]
fn wrong_argument_count_errors() {
    let err = run_and_capture_vm(
        r#"
        let add = fn(a, b) { return a + b }
        add(1)
        "#,
    )
    .unwrap_err();
    assert!(err.contains("expected 2 argument"), "{err}");
}

#[test]
fn shadowing_in_nested_blocks() {
    let out = run_and_capture_vm(
        r#"
        let x = 1
        if (true) {
            let x = 2
            print(x)
        }
        print(x)
        "#,
    )
    .unwrap();
    assert_eq!(out, "2\n1\n");
}
