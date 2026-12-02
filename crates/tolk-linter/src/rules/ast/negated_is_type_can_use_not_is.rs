use crate::rules::diagnostic::{Annotation, Applicability, Diagnostic, Edit, Fix};
use crate::rules::violation::Violation;
use crate::{Checker, FixAvailability};
use tolk_macros::ViolationMetadata;
use tolk_resolver::AstNodeSpanExt;
use tolk_resolver::file_index::FileId;
use tolk_syntax::AstNode;
use tolk_syntax::ast::expressions::{Expr, IsType, Unary};

/// ### What it does
/// Detects negated type checks written as `!(a is T)`.
///
/// ### Why is this bad?
/// Tolk has a dedicated `!is` operator, which is clearer than negating `is`.
///
/// ### Example
/// ```tolk twoslash
/// if (!(value is int)) {
/// //  ^^^^^^^^^^^^^^^ S008: negated `is` type check can use `!is`
///     return;
/// }
/// ```
///
/// Use instead:
/// ```tolk
/// if (value !is int) {
///     return;
/// }
/// ```
#[derive(ViolationMetadata)]
#[violation_metadata(stable_since = "v1.0.0")]
pub struct NegatedIsTypeCanUseNotIs;

impl Violation for NegatedIsTypeCanUseNotIs {
    const FIX_AVAILABILITY: FixAvailability = FixAvailability::Always;

    fn message(&self) -> String {
        "negated `is` type check can use `!is`".to_string()
    }
}

pub fn check_unary(checker: &mut Checker, file_id: FileId, node: &Unary) -> Option<()> {
    let file = checker.file_db.get_by_id(file_id)?;
    let source = file.source().source.as_ref();

    let replacement = not_is_replacement(source, node)?;

    let diagnostic = Diagnostic::warning_for(file_id, NegatedIsTypeCanUseNotIs)
        .with_annotations(vec![Annotation {
            span: node.span(),
            message: Some("can be written with `!is`".to_string()),
            is_primary: true,
            tags: vec![],
        }])
        .with_fixes(vec![Fix {
            message: "use `!is` operator".to_string(),
            edits: vec![Edit {
                span: node.span(),
                replacement,
                file_id,
            }],
            applicability: Applicability::Auto,
        }])
        .with_help("replace `!(a is T)` with `a !is T`");
    checker.emit_diagnostic(diagnostic);
    Some(())
}

fn not_is_replacement(source: &str, node: &Unary) -> Option<String> {
    if node.operator_name(source) != "!" {
        return None;
    }

    let argument = node.argument()?;
    let is_type = as_is_type(argument)?;
    if is_type.operator_name(source) != "is" {
        return None;
    }

    let replacement = build_not_is_replacement(source, is_type)?;
    Some(if needs_parentheses(node, source) {
        format!("({replacement})")
    } else {
        replacement
    })
}

fn as_is_type(expr: Expr) -> Option<IsType> {
    match expr {
        Expr::IsType(is_type) => Some(is_type),
        Expr::Paren(paren) => match paren.inner()? {
            Expr::IsType(is_type) => Some(is_type),
            _ => None,
        },
        _ => None,
    }
}

/// Without the `!(...)` wrapper the replacement starts with the checked expression and ends
/// with a type, so some parents would parse it differently.
fn needs_parentheses(node: &Unary, source: &str) -> bool {
    let syntax = node.syntax();
    let Some(parent) = syntax.parent() else {
        return false;
    };

    match parent.kind() {
        // `!!(a is T)` would become `!a !is T`, negating `a` instead of the type check.
        "unary_operator" => true,
        // `!(a is T) ? x : y` would become `a !is T ? x : y`, where `T?` is a nullable type.
        "ternary_operator" => parent.child_by_field_name("condition") == Some(syntax),
        // `!(a is T) | b` would become `a !is T | b`, where `T | b` is a union type, and
        // `<` would start generic arguments of `T`.
        "binary_operator" => {
            parent.start_byte() == syntax.start_byte()
                && parent
                    .child_by_field_name("operator_name")
                    .and_then(|operator| operator.utf8_text(source.as_bytes()).ok())
                    .is_some_and(|operator| matches!(operator, "|" | "<"))
        }
        _ => false,
    }
}

fn build_not_is_replacement(source: &str, is_type: IsType) -> Option<String> {
    let operator = is_type.operator()?;
    let is_span = is_type.span();
    let operator_span = operator.span();

    let start = operator_span.start.checked_sub(is_span.start)? as usize;
    let end = operator_span.end.checked_sub(is_span.start)? as usize;

    let is_text = is_type.text(source);
    let bytes = is_text.as_bytes();
    let prefix = std::str::from_utf8(bytes.get(..start)?).ok()?;
    let suffix = std::str::from_utf8(bytes.get(end..)?).ok()?;

    Some(format!("{prefix}!is{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::not_is_replacement;
    use tolk_syntax::{NodeTraversalExt, TryFromNode, Unary, parse};

    fn replacement_for(expr: &str) -> String {
        let code = format!("fun main(a: int?, flag: bool) {{ val b = {expr}; }}");
        let file = parse(&code).expect("parse failed");
        let source = file.source.as_ref();
        file.root_node()
            .traverse()
            .filter_map(|node| Unary::try_from_node(node).ok())
            .find_map(|unary| not_is_replacement(source, &unary))
            .expect("negated `is` not found")
    }

    #[test]
    fn drops_parentheses_when_the_parent_parses_the_same() {
        assert_eq!(replacement_for("!(a is int)"), "a !is int");
        assert_eq!(replacement_for("!(a is int) && flag"), "a !is int");
        assert_eq!(replacement_for("!(a is int) == flag"), "a !is int");
        assert_eq!(replacement_for("flag | !(a is int)"), "a !is int");
        assert_eq!(replacement_for("flag ? !(a is int) : false"), "a !is int");
    }

    #[test]
    fn keeps_parentheses_in_ternary_condition() {
        assert_eq!(replacement_for("!(a is int) ? 1 : 2"), "(a !is int)");
    }

    #[test]
    fn keeps_parentheses_under_unary_operator() {
        assert_eq!(replacement_for("!!(a is int)"), "(a !is int)");
    }

    #[test]
    fn keeps_parentheses_before_type_continuation() {
        assert_eq!(replacement_for("!(a is int) | flag"), "(a !is int)");
        assert_eq!(replacement_for("!(a is int) < flag"), "(a !is int)");
    }
}
