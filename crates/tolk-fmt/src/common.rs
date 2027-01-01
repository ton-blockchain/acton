use crate::comments::CommentKind;
use crate::pretty::RcDoc;
use crate::{Context, FormatRange, comments};
use tree_sitter::Node;

pub struct ListOptions<'a> {
    pub separator: RcDoc<'a>,
    /// Some fixed-arity forms, such as `assert(condition, code)`, reject a trailing comma.
    pub trailing_separator: bool,
    pub brackets: (RcDoc<'a>, RcDoc<'a>),
    pub multiline_threshold: usize,
    pub single_line_edge_space: bool,
    pub never_break_if_items_lt: usize,
}

impl Default for ListOptions<'_> {
    fn default() -> Self {
        Self {
            separator: RcDoc::text(","),
            trailing_separator: true,
            brackets: (RcDoc::text("("), RcDoc::text(")")),
            multiline_threshold: 5,
            single_line_edge_space: false,
            never_break_if_items_lt: 0,
        }
    }
}

impl<'a> ListOptions<'a> {
    #[must_use]
    pub fn curly_bracket_body() -> ListOptions<'a> {
        ListOptions {
            brackets: (RcDoc::text("{"), RcDoc::text("}")),
            separator: RcDoc::nil(),
            multiline_threshold: 0, // always break
            ..Default::default()
        }
    }

    #[must_use]
    pub fn triangle_bracket_list() -> ListOptions<'a> {
        ListOptions {
            brackets: (RcDoc::text("<"), RcDoc::text(">")),
            ..Default::default()
        }
    }
}

struct ItemDocInfo<'tree, 'a, 'ctx> {
    doc: RcDoc<'a>,
    comments: Option<&'ctx Vec<comments::Comment<'tree>>>,
    node: Node<'tree>,
    ignored: bool,
    group_max_width: usize,
}

/// Prints list items and owns their outer comments and separators. Item printers must
/// leave those comments to this function so separators precede inline line comments.
pub fn print_list<'a, 'tree, T, F, N, P>(
    ctx: &Context<'tree>,
    items: &[T],
    item_printer: F,
    node_extractor: N,
    lonely_comments_extractor: P,
    options: ListOptions<'a>,
) -> Option<RcDoc<'a>>
where
    F: Fn(&Context<'tree>, &T) -> Option<RcDoc<'a>>,
    N: Fn(&T) -> Node<'tree>,
    P: FnOnce(&Context<'tree>) -> Vec<Node<'tree>>,
{
    if items.is_empty() {
        let lonely_comments = lonely_comments_extractor(ctx);

        if lonely_comments.is_empty() {
            return Some(RcDoc::concat([options.brackets.0, options.brackets.1]));
        }

        let mut docs = vec![RcDoc::hardline()];
        for comment in lonely_comments {
            docs.push(print_comment_node(ctx, &comment));
            docs.push(RcDoc::hardline());
        }

        return Some(RcDoc::concat([
            options.brackets.0,
            RcDoc::concat(docs).nest(4),
            options.brackets.1,
        ]));
    }

    let has_comments = items.iter().any(|item| {
        ctx.comments
            .get(&node_extractor(item))
            .is_some_and(|cs| !cs.is_empty())
    });

    let force_single_line = options.never_break_if_items_lt > 0
        && items.len() < options.never_break_if_items_lt
        && !has_comments;

    let is_multiline =
        !force_single_line && (items.len() > options.multiline_threshold || has_comments);
    let (separator, item_separator) = if is_multiline {
        (RcDoc::hardline(), RcDoc::hardline())
    } else if force_single_line {
        (RcDoc::space(), RcDoc::space())
    } else {
        (RcDoc::line(), RcDoc::line())
    };

    let mut item_docs_with_info: Vec<ItemDocInfo<'tree, 'a, '_>> = Vec::with_capacity(items.len());
    let mut current_group_start = 0;
    let mut current_group_max_width = 0;

    let sep_width = doc_width(&options.separator);

    for (i, item) in items.iter().enumerate() {
        let node = node_extractor(item);
        let comments = ctx.comments.get(&node);

        // check if we need to start a new group for alignment
        if i > 0 {
            let prev_node = node_extractor(&items[i - 1]);
            if empty_lines_between(ctx, &prev_node, &node) > 1 {
                // new group started, backfill previous group with their max width
                for info in item_docs_with_info
                    .iter_mut()
                    .take(i)
                    .skip(current_group_start)
                {
                    info.group_max_width = current_group_max_width;
                }
                current_group_start = i;
                current_group_max_width = 0;
            }
        }

        if !should_format_node(ctx, &node) {
            let doc = print_original_node_text_inline(ctx, &node);
            item_docs_with_info.push(ItemDocInfo {
                doc,
                comments,
                node,
                ignored: false,
                group_max_width: 0,
            });
            continue;
        }

        if comments::has_fmt_ignore(ctx, comments) {
            // Preserve the item itself; the list still owns its separators and comments.
            let doc = print_original_node_text_inline(ctx, &node);
            item_docs_with_info.push(ItemDocInfo {
                doc,
                comments,
                node,
                ignored: true,
                group_max_width: 0,
            });
            continue;
        }

        let doc = item_printer(ctx, item)?;
        let width = doc_width(&doc)
            + if i + 1 < items.len() || options.trailing_separator {
                sep_width
            } else {
                0
            };

        let has_inline =
            comments.is_some_and(|cs| cs.iter().any(|c| c.kind == CommentKind::Inline));

        if has_inline && is_multiline {
            current_group_max_width = current_group_max_width.max(width);
        }
        item_docs_with_info.push(ItemDocInfo {
            doc,
            comments,
            node,
            ignored: false,
            group_max_width: 0,
        });
    }

    // fill max width for the last group
    let len = item_docs_with_info.len();
    for info in item_docs_with_info
        .iter_mut()
        .take(len)
        .skip(current_group_start)
    {
        info.group_max_width = current_group_max_width;
    }

    let mut docs = vec![if is_multiline {
        separator.clone()
    } else if force_single_line {
        if options.single_line_edge_space {
            RcDoc::space()
        } else {
            RcDoc::nil()
        }
    } else if options.single_line_edge_space {
        RcDoc::line()
    } else {
        RcDoc::line_()
    }];

    for (i, info) in item_docs_with_info.into_iter().enumerate() {
        let is_last = i == len - 1;

        comments::print_leading_comments(ctx, &mut docs, info.comments);

        docs.push(info.doc);

        if is_last {
            if !force_single_line && options.trailing_separator {
                docs.push(RcDoc::flat_alt(options.separator.clone(), RcDoc::nil()));
            }
        } else {
            docs.push(options.separator.clone());
        }

        if is_multiline && !info.ignored {
            comments::print_inline_comments_with_alignment(
                ctx,
                &mut docs,
                info.comments,
                info.group_max_width,
            );
        } else {
            comments::print_inline_comments(ctx, &mut docs, info.comments);
        }

        if is_last {
            if is_multiline {
                docs.push(RcDoc::hardline());
            } else if force_single_line {
                if options.single_line_edge_space {
                    docs.push(RcDoc::space());
                }
            } else if options.single_line_edge_space {
                docs.push(RcDoc::line());
            } else {
                docs.push(RcDoc::line_());
            }
        } else {
            docs.push(item_separator.clone());
        }

        comments::print_trailing_comments(ctx, &mut docs, info.comments);

        if let Some(next) = items.get(i + 1) {
            print_blank_lines_between(ctx, &mut docs, &info.node, &node_extractor(next));
        }
    }

    Some(RcDoc::group(RcDoc::concat([
        options.brackets.0,
        RcDoc::concat(docs).nest(4),
        options.brackets.1,
    ])))
}

#[must_use]
pub fn print_comment_node<'a>(ctx: &Context<'_>, comment: &Node) -> RcDoc<'a> {
    let text = comment.utf8_text(ctx.code.as_ref().as_ref()).unwrap_or("");
    RcDoc::text(text.to_owned())
}

/// Finds comments inside an empty list or body, where there is no item to own them.
pub(crate) fn collect_lonely_comments(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|node| node.kind() == "comment")
        .collect()
}

/// Preserves explicit list layout without treating newlines inside an item as list separators.
pub(crate) fn list_has_top_level_newline<'tree>(
    ctx: &Context<'_>,
    node: Node<'tree>,
    items: impl IntoIterator<Item = Node<'tree>>,
) -> bool {
    let source = ctx.code.as_bytes();
    let mut previous_end = node.start_byte().saturating_add(1);
    for item in items {
        if source[previous_end..item.start_byte()].contains(&b'\n') {
            return true;
        }
        previous_end = item.end_byte();
    }
    source[previous_end..node.end_byte().saturating_sub(1)].contains(&b'\n')
}

#[must_use]
pub fn print_original_node_text<'a>(ctx: &Context<'_>, node: &Node) -> RcDoc<'a> {
    let mut docs = vec![];
    let comments = ctx.comments.get(node);

    comments::print_leading_comments(ctx, &mut docs, comments);

    docs.push(print_original_node_text_inline(ctx, node));

    comments::print_inline_comments(ctx, &mut docs, comments);
    docs.push(RcDoc::hardline());
    comments::print_trailing_comments(ctx, &mut docs, comments);

    RcDoc::concat(docs)
}

#[must_use]
pub(crate) fn print_original_node_text_inline<'a>(ctx: &Context<'_>, node: &Node) -> RcDoc<'a> {
    RcDoc::text(original_node_text(ctx, node))
}

fn original_node_text(ctx: &Context<'_>, node: &Node) -> String {
    let text = node.utf8_text(ctx.code.as_ref().as_ref()).unwrap_or("");
    let mut text = text.to_owned();

    // Semicolon is not a part of some CST nodes, so we need to add it manually if missing.
    let need_semicolon = matches!(
        node.kind(),
        "local_vars_declaration"
            | "return_statement"
            | "do_while_statement"
            | "break_statement"
            | "continue_statement"
            | "throw_statement"
            | "assert_statement"
            | "expression_statement"
    );

    if need_semicolon && !text.ends_with(';') {
        text.push(';');
    }

    text
}

#[must_use]
pub(crate) fn should_format_node(ctx: &Context<'_>, node: &Node) -> bool {
    match ctx.options.range {
        Some(range) => node_intersects_range(node, range),
        None => true,
    }
}

fn node_intersects_range(node: &Node, range: FormatRange) -> bool {
    let node_start = node.start_position();
    let node_end = node.end_position();

    if node_end.row < range.start.line
        || (node_end.row == range.start.line && node_end.column <= range.start.character)
    {
        return false;
    }

    if node_start.row > range.end.line
        || (node_start.row == range.end.line && node_start.column >= range.end.character)
    {
        return false;
    }

    true
}

#[must_use]
pub fn print_node_text<'a>(ctx: &Context<'_>, ident: &Node) -> Option<RcDoc<'a>> {
    let text = ident.utf8_text(ctx.code.as_ref().as_ref()).ok()?.to_owned();
    Some(RcDoc::text(text))
}

/// The caller supplies the first line break. Use its usual blank line count
/// only if the selection spans the gap between both syntax nodes.
pub(crate) fn blank_lines<'a>(
    ctx: &Context<'_>,
    top: Node,
    bottom: Node,
    formatted: usize,
) -> RcDoc<'a> {
    let count = if should_format_node(ctx, &top) && should_format_node(ctx, &bottom) {
        formatted
    } else {
        bottom
            .start_position()
            .row
            .saturating_sub(top.end_position().row + 1)
    };
    RcDoc::concat(std::iter::repeat_n(RcDoc::hardline(), count))
}

/// Measure the gap between items from the outside edges of their comments.
pub(crate) fn print_blank_lines_between(
    ctx: &Context<'_>,
    docs: &mut Vec<RcDoc<'_>>,
    top: &Node,
    bottom: &Node,
) {
    let first = first_with_comments(ctx, *bottom);
    if first.start_position().row > top.end_position().row + 1 {
        // A separator or a multiline inline comment can follow the previous item.
        let last = first.prev_sibling().unwrap_or(*top);
        docs.push(blank_lines(ctx, last, first, 1));
    }
}

/// Row distance to the next item, including the required line break.
#[must_use]
pub fn empty_lines_between(ctx: &Context<'_>, top: &Node, bottom: &Node) -> usize {
    let bottom_line = first_with_comments(ctx, *bottom).start_position().row;
    bottom_line.saturating_sub(top.end_position().row)
}

fn first_with_comments<'tree>(ctx: &Context<'tree>, node: Node<'tree>) -> Node<'tree> {
    ctx.comments
        .get(&node)
        .and_then(|comments| {
            comments.iter().find(|c| {
                matches!(
                    c.kind,
                    CommentKind::Leading | CommentKind::LeadingWithEmptyLine
                )
            })
        })
        .and_then(|comment| comment.nodes.first())
        .copied()
        .unwrap_or(node)
}

#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn print_sections(sections: Vec<Vec<RcDoc>>) -> RcDoc {
    let mut final_docs = Vec::with_capacity(sections.len());
    for (i, section) in sections.iter().enumerate() {
        if section.is_empty() {
            continue;
        }

        let doc = RcDoc::concat(section.clone());
        final_docs.push(doc);

        if i < sections.len() - 1 && !sections[i + 1].is_empty() {
            final_docs.push(RcDoc::hardline());
        }
    }

    // final new line
    final_docs.push(RcDoc::hardline());

    RcDoc::concat(final_docs)
}

#[must_use]
pub fn doc_width(doc: &RcDoc) -> usize {
    struct MeasureWriter {
        last_line_len: usize,
    }

    impl crate::pretty::Render for MeasureWriter {
        type Error = std::fmt::Error;

        fn write_str(&mut self, s: &str) -> Result<usize, Self::Error> {
            for c in s.chars() {
                if c == '\n' {
                    self.last_line_len = 0;
                } else {
                    self.last_line_len += 1;
                }
            }
            Ok(s.len())
        }

        fn fail_doc(&self) -> Self::Error {
            std::fmt::Error
        }
    }

    impl<'a, A> crate::pretty::RenderAnnotated<'a, A> for MeasureWriter {
        fn push_annotation(&mut self, _: &'a A) -> Result<(), Self::Error> {
            Ok(())
        }

        fn pop_annotation(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    let mut writer = MeasureWriter { last_line_len: 0 };
    doc.render_raw(usize::MAX, &mut writer).ok();
    writer.last_line_len
}
