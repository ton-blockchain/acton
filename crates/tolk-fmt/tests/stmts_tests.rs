mod common;

use crate::common::{check, check_with_width};
use expect_test::expect;

// Healthy tests to check if nothing is broken while formatting

#[test]
fn test_binary_condition_uses_the_if_header_indentation() {
    check_with_width(
        r"
            fun test() {
                if (
                    (storage.currentElections == null) || (srcWcAndHash.0 != -1) ||
                        (srcWcAndHash.1 != configAddr)
                ) {}
            }
        ",
        expect![[r"
            fun test() {
                if (
                    (storage.currentElections == null) || (srcWcAndHash.0 != -1) ||
                    (srcWcAndHash.1 != configAddr)
                ) {}
            }"]],
        100,
    );
}

#[test]
fn test_binary_expressions_use_control_flow_header_indentation() {
    check_with_width(
        r"
            fun test() {
                while (firstLongCondition && secondLongCondition && thirdLongCondition) {}
                do {} while (firstLongCondition && secondLongCondition && thirdLongCondition);
                assert (firstLongCondition && secondLongCondition && thirdLongCondition) throw 1000;
                repeat (firstLongOperand + secondLongOperand + thirdLongOperand) {}
                match (firstLongOperand + secondLongOperand + thirdLongOperand) {
                    else => return 0
                }
            }
        ",
        expect![[r"
            fun test() {
                while (
                    firstLongCondition &&
                    secondLongCondition &&
                    thirdLongCondition
                ) {}
                do {} while (
                    firstLongCondition &&
                    secondLongCondition &&
                    thirdLongCondition
                );
                assert (
                    firstLongCondition &&
                    secondLongCondition &&
                    thirdLongCondition
                ) throw 1000;
                repeat (
                    firstLongOperand +
                    secondLongOperand +
                    thirdLongOperand
                ) {}
                match (
                    firstLongOperand +
                    secondLongOperand +
                    thirdLongOperand
                ) {
                    else => return 0,
                }
            }"]],
        40,
    );
}

#[test]
fn test_binary_condition_comments_use_the_header_indentation() {
    check(
        r"
            fun test() {
                if (firstLongCondition // condition
                    && secondLongCondition) {}
            }
        ",
        expect![[r"
            fun test() {
                if (
                    firstLongCondition // condition
                    && secondLongCondition
                ) {}
            }"]],
    );
}

#[test]
fn test_header_line_comments_stay_inside_the_parentheses() {
    check(
        r"
            fun test(x: int?) {
                if (x == null) // if
                {
                    return;
                } else if (x > 0) // else if
                {
                    return;
                }
                if (x == 0 // inside
                ) {}
                while (x > 0) // while
                {}
                repeat (x) // repeat
                {}
                do {} while (x > 0 // do while
                );
                match (x) // match
                {
                    else => return,
                }
                try {} catch (e) // catch
                {}
                try {} catch (e, // first
                    arg) // second
                {}
            }
        ",
        expect![[r"
            fun test(x: int?) {
                if (
                    x == null // if
                ) {
                    return;
                } else if (
                    x > 0 // else if
                ) {
                    return;
                }
                if (
                    x == 0 // inside
                ) {}
                while (
                    x > 0 // while
                ) {}
                repeat (
                    x // repeat
                ) {}
                do {} while (
                    x > 0 // do while
                );
                match (
                    x // match
                ) {
                    else => return,
                }
                try {} catch (
                    e // catch
                ) {}
                try {} catch (
                    e,  // first
                    arg // second
                ) {}
            }"]],
    );
}

#[test]
fn test_header_block_comments_keep_the_compact_layout() {
    check(
        r"
            fun test(x: int) {
                if (x > 0) /* if */ {}
                while (x > 0) /* while */ {}
                try {} catch (e) /* catch */ {}
            }
        ",
        expect![[r"
            fun test(x: int) {
                if (x > 0 /* if */) {}
                while (x > 0 /* while */) {}
                try {} catch (e /* catch */) {}
            }"]],
    );
}

#[test]
fn test_binary_continuations_outside_headers_keep_their_indentation() {
    check_with_width(
        r"
            fun test() {
                return firstLongOperand + secondLongOperand + thirdLongOperand;
            }
            fun another() {
                if (check(firstLongOperand + secondLongOperand + thirdLongOperand)) {}
                assert(ready, firstLongOperand + secondLongOperand + thirdLongOperand);
            }
        ",
        expect![[r"
            fun test() {
                return firstLongOperand +
                    secondLongOperand +
                    thirdLongOperand;
            }

            fun another() {
                if (
                    check(
                        firstLongOperand +
                            secondLongOperand +
                            thirdLongOperand,
                    )
                ) {}
                assert(ready, firstLongOperand +
                    secondLongOperand +
                    thirdLongOperand);
            }"]],
        40,
    );
}

#[test]
fn test_if_statement() {
    check(
        "fun test() { if (true) { return 1; } else { return 0; } }",
        expect![[r"
                fun test() {
                    if (true) {
                        return 1;
                    } else {
                        return 0;
                    }
                }"]],
    );
}

#[test]
fn test_if_without_else() {
    check(
        "fun test() { if (true) { return 1; } }",
        expect![[r"
                fun test() {
                    if (true) {
                        return 1;
                    }
                }"]],
    );
}

#[test]
fn test_if_else() {
    check(
        "fun test() { if (true) { return 1; } else { return 0; } }",
        expect![[r"
                fun test() {
                    if (true) {
                        return 1;
                    } else {
                        return 0;
                    }
                }"]],
    );
}

#[test]
fn test_if_else_if() {
    check(
        "fun test() { if (x > 10) { return 1; } else if (x > 5) { return 2; } }",
        expect![[r"
                fun test() {
                    if (x > 10) {
                        return 1;
                    } else if (x > 5) {
                        return 2;
                    }
                }"]],
    );
}

#[test]
fn test_destructuring_comments() {
    check(
        "fun main() {
                val [
                    // leading
                    a, // inline
                    b
                    // trailing
                ] = x;
                val (
                    // leading tensor
                    c, // inline tensor
                    d
                    // trailing tensor
                ) = y;
            }",
        expect![[r"
                fun main() {
                    val [
                        // leading
                        a, // inline
                        b,
                        // trailing
                    ] = x;
                    val (
                        // leading tensor
                        c, // inline tensor
                        d,
                        // trailing tensor
                    ) = y;
                }"]],
    );
}

#[test]
fn test_if_else_if_else() {
    check(
        "fun test() { if (x > 10) { return 1; } else if (x > 5) { return 2; } else { return 0; } }",
        expect![[r"
                fun test() {
                    if (x > 10) {
                        return 1;
                    } else if (x > 5) {
                        return 2;
                    } else {
                        return 0;
                    }
                }"]],
    );
}

#[test]
fn test_nested_if() {
    check(
        "fun test() { if (x > 0) { if (y > 0) { return 1; } else { return 2; } } else { return 0; } }",
        expect![[r"
                fun test() {
                    if (x > 0) {
                        if (y > 0) {
                            return 1;
                        } else {
                            return 2;
                        }
                    } else {
                        return 0;
                    }
                }"]],
    );
}

#[test]
fn test_while_statement() {
    check(
        "fun test() { while (x < 10) { x = x + 1; } }",
        expect![[r"
                fun test() {
                    while (x < 10) {
                        x = x + 1;
                    }
                }"]],
    );
}

#[test]
fn test_repeat_statement() {
    check(
        "fun test() { repeat (10) { x = x + 1; } }",
        expect![[r"
                fun test() {
                    repeat (10) {
                        x = x + 1;
                    }
                }"]],
    );
}

#[test]
fn test_do_while_statement() {
    check(
        "fun test() { do { x = x + 1; } while (x < 10); }",
        expect![[r"
                fun test() {
                    do {
                        x = x + 1;
                    } while (x < 10);
                }"]],
    );
}

#[test]
fn test_local_vars() {
    check(
        "fun test() { var x = 10; val y: int = 20; val [a, b] = [1, 2]; }",
        expect![[r"
                fun test() {
                    var x = 10;
                    val y: int = 20;
                    val [a, b] = [1, 2];
                }"]],
    );
}

#[test]
fn test_var_without_type_without_init() {
    check(
        "fun test() { var x; }",
        expect![[r"
                fun test() {
                    var x;
                }"]],
    );
}

#[test]
fn test_val_without_type_without_init() {
    check(
        "fun test() { val y; }",
        expect![[r"
                fun test() {
                    val y;
                }"]],
    );
}

#[test]
fn test_var_with_type_without_init() {
    check(
        "fun test() { var x: int; }",
        expect![[r"
                fun test() {
                    var x: int;
                }"]],
    );
}

#[test]
fn test_val_with_type_without_init() {
    check(
        "fun test() { val y: slice; }",
        expect![[r"
                fun test() {
                    val y: slice;
                }"]],
    );
}

#[test]
fn test_var_without_type_with_init() {
    check(
        "fun test() { var x = 42; }",
        expect![[r"
                fun test() {
                    var x = 42;
                }"]],
    );
}

#[test]
fn test_val_without_type_with_init() {
    check(
        "fun test() { val y = \"hello\"; }",
        expect![[r#"
                fun test() {
                    val y = "hello";
                }"#]],
    );
}

#[test]
fn test_var_with_type_with_init() {
    check(
        "fun test() { var x: int = 42; }",
        expect![[r"
                fun test() {
                    var x: int = 42;
                }"]],
    );
}

#[test]
fn test_val_with_type_with_init() {
    check(
        "fun test() { val y: slice = \"hello\"; }",
        expect![[r#"
                fun test() {
                    val y: slice = "hello";
                }"#]],
    );
}

#[test]
fn test_var_redef() {
    check(
        "fun test() { var x redef; }",
        expect![[r"
                fun test() {
                    var x redef;
                }"]],
    );
}

#[test]
fn test_val_redef() {
    check(
        "fun test() { val y redef; }",
        expect![[r"
                fun test() {
                    val y redef;
                }"]],
    );
}

#[test]
fn test_single_tuple_destructuring() {
    check(
        "fun test() { var [a] = [1]; }",
        expect![[r"
                fun test() {
                    var [a] = [1];
                }"]],
    );
}

#[test]
fn test_tuple_destructuring() {
    check(
        "fun test() { var [a, b] = [1, 2]; }",
        expect![[r"
                fun test() {
                    var [a, b] = [1, 2];
                }"]],
    );
}

#[test]
fn test_tuple_destructuring_with_types() {
    check(
        "fun test() { var [a: int, b: slice] = [1, 2]; }",
        expect![[r"
                fun test() {
                    var [a: int, b: slice] = [1, 2];
                }"]],
    );
}

#[test]
fn test_single_tensor_destructuring() {
    check(
        "fun test() { var (a) = (1); }",
        expect![[r"
                fun test() {
                    var (a) = (1);
                }"]],
    );
}

#[test]
fn test_tensor_destructuring() {
    check(
        "fun test() { var (a, b) = (1, 2); }",
        expect![[r"
                fun test() {
                    var (a, b) = (1, 2);
                }"]],
    );
}

#[test]
fn test_tensor_destructuring_with_types() {
    check(
        "fun test() { var (a: int, b: slice) = (1, 2); }",
        expect![[r"
                fun test() {
                    var (a: int, b: slice) = (1, 2);
                }"]],
    );
}

#[test]
fn test_nested_destructuring() {
    check(
        "fun test() { var [[a, b], (c, d)] = [[1, 2], (3, 4)]; }",
        expect![[r"
                fun test() {
                    var [[a, b], (c, d)] = [[1, 2], (3, 4)];
                }"]],
    );
}

#[test]
fn test_complex_destructuring() {
    check(
        "fun test() { var  [a: int, b, c redef] = [1, 2, 3]; }",
        expect![[r"
                fun test() {
                    var [a: int, b, c redef] = [1, 2, 3];
                }"]],
    );
}

#[test]
fn test_return_without_expression() {
    check(
        "fun test() { return; }",
        expect![[r"
                fun test() {
                    return;
                }"]],
    );
}

#[test]
fn test_return_with_expression() {
    check(
        "fun test() { return 42; }",
        expect![[r"
                fun test() {
                    return 42;
                }"]],
    );
}

#[test]
fn test_throw_with_expression() {
    check(
        "fun test() { throw 100; }",
        expect![[r"
                fun test() {
                    throw 100;
                }"]],
    );
}

#[test]
fn test_return_in_match_arm() {
    check(
        "fun test() { match (x) { 1 => return 10, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => return 10,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_throw_in_match_arm() {
    check(
        "fun test() { match (x) { 1 => throw 100, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => throw 100,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_assert_comma_syntax() {
    check(
        "fun test() { assert(x > 0, 100); }",
        expect![[r"
                fun test() {
                    assert(x > 0, 100);
                }"]],
    );
}

#[test]
fn test_assert_comma_syntax_preserves_condition_comments() {
    check(
        r"
            fun test(min: int, max: int, expected: int) {
                assert(
                    (min == expected) && // No seqNr skipped
                    (max >= min), // valid root range
                    100
                );
            }
        ",
        expect![[r"
            fun test(min: int, max: int, expected: int) {
                assert(
                    (min == expected) &&
                        // No seqNr skipped
                        (max >= min), // valid root range
                    100
                );
            }"]],
    );
}

#[test]
fn test_assert_comma_syntax_preserves_argument_comments() {
    check(
        r"
            fun test(ready: bool, errorCode: int) {
                assert(
                    // Check readiness
                    ready, // condition
                    // Report failure
                    errorCode // error code
                );
            }
        ",
        expect![[r"
            fun test(ready: bool, errorCode: int) {
                assert(
                    // Check readiness
                    ready,    // condition
                    // Report failure
                    errorCode // error code
                );
            }"]],
    );
}

#[test]
fn test_assert_comma_syntax_preserves_comments_in_match_arm() {
    check(
        r"
            fun test(value: int) {
                match (value) {
                    0 => assert(
                        value > 0, // condition
                        100 // error code
                    ),
                    else => {}
                }
            }
        ",
        expect![[r"
            fun test(value: int) {
                match (value) {
                    0 => assert(
                        value > 0, // condition
                        100        // error code
                    ),
                    else => {}
                }
            }"]],
    );
}

#[test]
fn test_assert_throw_syntax() {
    check(
        "fun test() { assert (x > 0) throw 100; }",
        expect![[r"
                fun test() {
                    assert (x > 0) throw 100;
                }"]],
    );
}

#[test]
fn test_assert_throw_syntax_preserves_condition_comments() {
    for width in [40, 80, 100] {
        check_with_width(
            r"
                fun test(ready: bool) {
                    assert(ready) // condition
                        throw 100;
                }
            ",
            expect![[r"
                fun test(ready: bool) {
                    assert (
                        ready // condition
                    ) throw 100;
                }"]],
            width,
        );
    }
}

#[test]
fn test_try_catch_no_vars() {
    check(
        "fun test() { try { risky(); } catch { return 0; } }",
        expect![[r"
                fun test() {
                    try {
                        risky();
                    } catch {
                        return 0;
                    }
                }"]],
    );
}

#[test]
fn test_try_catch_one_var() {
    check(
        "fun test() { try { risky(); } catch (e) { return e; } }",
        expect![[r"
                fun test() {
                    try {
                        risky();
                    } catch (e) {
                        return e;
                    }
                }"]],
    );
}

#[test]
fn test_try_catch_two_vars() {
    check(
        "fun test() { try { risky(); } catch (e, arg) { return e + arg; } }",
        expect![[r"
                fun test() {
                    try {
                        risky();
                    } catch (e, arg) {
                        return e + arg;
                    }
                }"]],
    );
}

#[test]
fn test_match_type_pattern() {
    check(
        "fun test() { match (x) { int => return 1, string => return 2, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        int => return 1,
                        string => return 2,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_expression_pattern() {
    check(
        "fun test() { match (x) { 1 => return 10, \"hello\" => return 20, else => return 0 } }",
        expect![[r#"
                fun test() {
                    match (x) {
                        1 => return 10,
                        "hello" => return 20,
                        else => return 0,
                    }
                }"#]],
    );
}

#[test]
fn test_match_block_body() {
    check(
        "fun test() { match (x) { 1 => { var y = 10; return y; } else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => {
                            var y = 10;
                            return y;
                        }
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_expression_body() {
    check(
        "fun test() { match (x) { 1 => x * 2, else => 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => x * 2,
                        else => 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_with_var_declaration() {
    check(
        "fun test() { match (var x = getValue()) { 1 => return 10, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (var x = getValue()) {
                        1 => return 10,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_break_statement() {
    check(
        "fun test() { while (true) { break; } }",
        expect![[r"
                fun test() {
                    while (true) {
                        break;
                    }
                }"]],
    );
}

#[test]
fn test_continue_statement() {
    check(
        "fun test() { while (true) { continue; } }",
        expect![[r"
                fun test() {
                    while (true) {
                        continue;
                    }
                }"]],
    );
}

#[test]
fn test_loop_transfers_in_match_arms() {
    check(
        r"fun test(x: int) { while (true) { match (x) {
            0 => break, // leave this loop
            1 => continue, // next iteration
            2 => { if (x > 0) { break; } continue; }
            else => { repeat (x) { match (x) { 0 => continue, else => break, } } break; }
        } } }",
        expect![[r"
            fun test(x: int) {
                while (true) {
                    match (x) {
                        0 => break,    // leave this loop
                        1 => continue, // next iteration
                        2 => {
                            if (x > 0) {
                                break;
                            }
                            continue;
                        }
                        else => {
                            repeat (x) {
                                match (x) {
                                    0 => continue,
                                    else => break,
                                }
                            }
                            break;
                        }
                    }
                }
            }"]],
    );
}

#[test]
fn test_loop_transfers_in_match_expression() {
    check(
        r"fun test(x: int) { var result = 10; while (true) {
            result = match (x) { 0 => { break; 20 } else => 30 };
            break;
        } return result; }",
        expect![[r"
            fun test(x: int) {
                var result = 10;
                while (true) {
                    result = match (x) {
                        0 => {
                            break;
                            20;
                        }
                        else => 30,
                    };
                    break;
                }
                return result;
            }"]],
    );
}

#[test]
fn test_do_while_continue_in_match() {
    check(
        r"fun test(x: int) { do { match (x) {
            0 => { x = 1; continue; } else => break,
        } } while (x < 0); }",
        expect![[r"
            fun test(x: int) {
                do {
                    match (x) {
                        0 => {
                            x = 1;
                            continue;
                        }
                        else => break,
                    }
                } while (x < 0);
            }"]],
    );
}

#[test]
fn test_empty_statement() {
    check("fun test() { ; }", expect!["fun test() {}"]);
}

#[test]
fn test_empty_statements() {
    check("fun test() { ;;;;;; }", expect!["fun test() {}"]);
}

#[test]
fn test_empty_statements_after_stmt() {
    check(
        "fun test() { val a = 100;;;;;; }",
        expect![[r"
                fun test() {
                    val a = 100;
                }"]],
    );
}

#[test]
fn test_expression_statement() {
    check(
        "fun test() { x = 42; }",
        expect![[r"
                fun test() {
                    x = 42;
                }"]],
    );
}

#[test]
fn test_function_call_expression() {
    check(
        "fun test() { doSomething(); }",
        expect![[r"
                fun test() {
                    doSomething();
                }"]],
    );
}

#[test]
fn test_while_with_complex_condition() {
    check(
        "fun test() { while (x > 0 && y < 10) { x = x - 1; y = y + 1; } }",
        expect![[r"
                fun test() {
                    while (x > 0 && y < 10) {
                        x = x - 1;
                        y = y + 1;
                    }
                }"]],
    );
}

#[test]
fn test_empty_block() {
    check(
        "fun test() { {} }",
        expect![[r"
                fun test() {
                    {}
                }"]],
    );
}

#[test]
fn test_match() {
    check(
        "fun test() { match (x) { 1 => { return 10; } else => return 0, } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => {
                            return 10;
                        }
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_arm_return_statement() {
    check(
        "fun test() { match (x) { 1 => return 10, 2 => return 20, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => return 10,
                        2 => return 20,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_arm_throw_statement() {
    check(
        "fun test() { match (x) { 1 => throw 100, 2 => throw 200, else => return 0 } }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => throw 100,
                        2 => throw 200,
                        else => return 0,
                    }
                }"]],
    );
}

#[test]
fn test_match_mixed_arm_bodies() {
    check(
        r"fun test() {
                match (x) {
                    1 => return 10,
                    2 => { var y = 20; return y; },
                    3 => throw 100,
                    4 => x * 2,
                    else => 0
                }
            }",
        expect![[r"
                fun test() {
                    match (x) {
                        1 => return 10,
                        2 => {
                            var y = 20;
                            return y;
                        }
                        3 => throw 100,
                        4 => x * 2,
                        else => 0,
                    }
                }"]],
    );
}

#[test]
fn test_deeply_nested_blocks() {
    check(
        r"fun test() {
                {
                    {
                        {
                            var x = 1;
                            {
                                var y = 2;
                                return x + y;
                            }
                        }
                    }
                }
            }",
        expect![[r"
                fun test() {
                    {
                        {
                            {
                                var x = 1;
                                {
                                    var y = 2;
                                    return x + y;
                                }
                            }
                        }
                    }
                }"]],
    );
}

#[test]
fn test_multiple_assert_statements() {
    check(
        r"fun test() {
                assert(x > 0, 100);
                assert (y != null) throw 101;
                assert(z >= 0, 102);
                return x + y + z;
            }",
        expect![[r"
                fun test() {
                    assert(x > 0, 100);
                    assert (y != null) throw 101;
                    assert(z >= 0, 102);
                    return x + y + z;
                }"]],
    );
}

#[test]
fn test_match_with_type_patterns() {
    check(
        r"fun test() {
                match (getValue()) {
                    int => return 1,
                    string => return 2,
                    bool => return 3,
                    else => throw 200
                }
            }",
        expect![[r"
                fun test() {
                    match (getValue()) {
                        int => return 1,
                        string => return 2,
                        bool => return 3,
                        else => throw 200,
                    }
                }"]],
    );
}

// Tests for line breaking behavior with small widths

#[test]
fn test_line_breaking_if_statement_small_width() {
    check_with_width(
        "fun test() { if (very_long_condition_that_should_break) { return 42; } }",
        expect![[r"
                fun test() {
                    if (
                        very_long_condition_that_should_break
                    ) {
                        return 42;
                    }
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_while_statement_small_width() {
    check_with_width(
        "fun test() { while (very_long_condition_that_should_break) { x = x + 1; } }",
        expect![[r"
                fun test() {
                    while (
                        very_long_condition_that_should_break
                    ) {
                        x = x + 1;
                    }
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_repeat_statement_small_width() {
    check_with_width(
        "fun test() { repeat (very_long_expression_that_should_break) { x = x + 1; } }",
        expect![[r"
                fun test() {
                    repeat (
                        very_long_expression_that_should_break
                    ) {
                        x = x + 1;
                    }
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_do_while_statement_small_width() {
    check_with_width(
        "fun test() { do { x = x + 1; } while (very_long_condition_that_should_break); }",
        expect![[r"
                fun test() {
                    do {
                        x = x + 1;
                    } while (
                        very_long_condition_that_should_break
                    );
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_assert_statement_small_width() {
    check_with_width(
        "fun test() { assert (very_long_condition_that_should_break) throw error_code; }",
        expect![[r"
                fun test() {
                    assert (
                        very_long_condition_that_should_break
                    ) throw error_code;
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_function_call_small_width() {
    check_with_width(
        "fun test() { very_long_function_name_that_should_break(arg1, arg2, arg3); }",
        expect![[r"
                fun test() {
                    very_long_function_name_that_should_break(
                        arg1,
                        arg2,
                        arg3,
                    );
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_match_expression_small_width() {
    check_with_width(
        r"fun test() {
                match (very_long_expression_that_should_break) {
                    1 => return 10,
                    2 => return 20,
                    else => return 0
                }
            }",
        expect![[r"
                fun test() {
                    match (
                        very_long_expression_that_should_break
                    ) {
                        1 => return 10,
                        2 => return 20,
                        else => return 0,
                    }
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_complex_expression_small_width() {
    check_with_width(
        "fun test() { x = a + b + c + d + e + f + g; }",
        expect![[r"
            fun test() {
                x = a + b + c +
                    d +
                    e +
                    f +
                    g;
            }"]],
        20,
    );
}

#[test]
fn test_line_breaking_nested_calls_small_width() {
    check_with_width(
        "fun test() { result = outer_function(inner_function(arg1, arg2), another_arg); }",
        expect![[r"
                fun test() {
                    result = outer_function(
                        inner_function(
                            arg1,
                            arg2,
                        ),
                        another_arg,
                    );
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_tuple_small_width() {
    check_with_width(
        "fun test() { var [a, b, c] = [value1, value2, value3]; }",
        expect![[r"
                fun test() {
                    var [a, b, c] = [
                        value1,
                        value2,
                        value3,
                    ];
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_tensor_small_width() {
    check_with_width(
        "fun test() { var (a, b, c) = (value1, value2, value3); }",
        expect![[r"
                fun test() {
                    var (a, b, c) = (
                        value1,
                        value2,
                        value3,
                    );
                }"]],
        30,
    );
}

#[test]
fn test_line_breaking_try_catch_small_width() {
    check_with_width(
        r"fun test() {
                try {
                    very_long_function_call_that_should_break();
                } catch (exception, code) {
                    handle_error(exception, code);
                }
            }",
        expect![[r"
                fun test() {
                    try {
                        very_long_function_call_that_should_break();
                    } catch (exception, code) {
                        handle_error(
                            exception,
                            code,
                        );
                    }
                }"]],
        20,
    );
}

// Comments tests

#[test]
fn test_empty_block_with_comment() {
    check(
        "fun main() {
                {
                    // comment
                }
            }",
        expect![[r"
                fun main() {
                    {
                        // comment
                    }
                }"]],
    );
}

#[test]
fn test_inline_comments_for_statements() {
    check(
        "fun main() {
                 val a = 100; // comment
                 val bbb = 20000; // comment 2
            }",
        expect![[r"
                fun main() {
                    val a = 100;     // comment
                    val bbb = 20000; // comment 2
                }"]],
    );
}

#[test]
fn test_inline_comments_grouping_for_statements() {
    check(
        "fun main() {
                 val a = 100; // comment

                 val bbb = 20000; // comment 2
            }",
        expect![[r"
                fun main() {
                    val a = 100; // comment

                    val bbb = 20000; // comment 2
                }"]],
    );
}

#[test]
fn test_inline_comments_grouping_for_statements_2() {
    check(
        "fun main() {
                 val a = 100; // comment
                 val bb = 100; // comment 2

                 val c = 20000; // comment 3
                 val ddddd = 20000; // comment 4
            }",
        expect![[r"
                fun main() {
                    val a = 100;  // comment
                    val bb = 100; // comment 2

                    val c = 20000;     // comment 3
                    val ddddd = 20000; // comment 4
                }"]],
    );
}

#[test]
fn test_comments_for_statements() {
    check_with_width(
        r"
                fun main() {
                    // comment 1
                    val a = 100; // comment 2

                    // comment 3

                    val b = 100;

                    // comment 4
                }",
        expect![[r"
                fun main() {
                    // comment 1
                    val a = 100; // comment 2

                    // comment 3

                    val b = 100;
                    // comment 4
                }"]],
        30,
    );
}
