use crate::integration::check::{run_rule_fix_test, run_rule_test};
use function_name::named;

const RULE_CODE: &str = "S008";

fn run_simple_test(group: &str, content: &str, name: &str) {
    run_rule_test(group, RULE_CODE, content, name);
}

fn run_fix_test(before: &str, after: &str, name: &str) {
    run_rule_fix_test(RULE_CODE, before, after, name);
}

#[test]
#[named]
fn test_check_negated_is_type_can_use_not_is_reports_negated_is() {
    run_simple_test(
        "negated_is_type_can_use_not_is",
        r"
            fun main(a: int?) {
                val b = !(a is int);
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_check_negated_is_type_can_use_not_is_reports_with_nested_parens() {
    run_simple_test(
        "negated_is_type_can_use_not_is",
        r"
            fun main(a: int?) {
                val b = !(((a)) is int);
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_check_negated_is_type_can_use_not_is_ignores_not_is() {
    run_simple_test(
        "negated_is_type_can_use_not_is",
        r"
            fun main(a: int?) {
                val b = a !is int;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_check_negated_is_type_can_use_not_is_ignores_non_is_negation() {
    run_simple_test(
        "negated_is_type_can_use_not_is",
        r"
            fun main(flag: bool) {
                val b = !flag;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_check_negated_is_type_can_use_not_is_ignores_negated_not_is() {
    run_simple_test(
        "negated_is_type_can_use_not_is",
        r"
            fun main(a: int?) {
                val b = !(a !is int);
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is() {
    run_fix_test(
        r"
            fun main(a: int?) {
                val b = !(a is int);
                b;
            }
        ",
        r"
            fun main(a: int?) {
                val b = a !is int;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_with_nested_parens() {
    run_fix_test(
        r"
            fun main(a: int?) {
                val b = !(((a)) is int);
                b;
            }
        ",
        r"
            fun main(a: int?) {
                val b = ((a)) !is int;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_keeps_parens_in_ternary_condition() {
    run_fix_test(
        r"
            fun main(a: int?) {
                val b = !(a is int) ? 1 : 2;
                b;
            }
        ",
        r"
            fun main(a: int?) {
                val b = (a !is int) ? 1 : 2;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_keeps_parens_in_nested_ternary_condition() {
    run_fix_test(
        r"
            fun main(a: int?, flag: bool) {
                val b = flag && !(a is int) ? 1 : 2;
                b;
            }
        ",
        r"
            fun main(a: int?, flag: bool) {
                val b = flag && (a !is int) ? 1 : 2;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_keeps_parens_under_unary_operator() {
    run_fix_test(
        r"
            fun main(a: int?) {
                val b = !!(a is int);
                b;
            }
        ",
        r"
            fun main(a: int?) {
                val b = !(a !is int);
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_keeps_parens_before_bitwise_or() {
    run_fix_test(
        r"
            fun main(a: int?, flag: bool) {
                val b = !(a is int) | flag;
                b;
            }
        ",
        r"
            fun main(a: int?, flag: bool) {
                val b = (a !is int) | flag;
                b;
            }
        ",
        function_name!(),
    );
}

#[test]
#[named]
fn test_fix_negated_is_type_can_use_not_is_drops_parens_in_other_operands() {
    run_fix_test(
        r"
            fun main(a: int?, flag: bool) {
                val b = !(a is int) && flag;
                val c = flag | !(a is int);
                val d = flag ? !(a is int) : false;
                b;
                c;
                d;
            }
        ",
        r"
            fun main(a: int?, flag: bool) {
                val b = a !is int && flag;
                val c = flag | a !is int;
                val d = flag ? a !is int : false;
                b;
                c;
                d;
            }
        ",
        function_name!(),
    );
}
