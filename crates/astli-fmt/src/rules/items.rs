//! A file's and a scope's items, the shell a header, items and an end make,
//! and the bodies of `specify` and of a UDP's table.

use astli_syntax::{
    SyntaxElement, SyntaxKind, SyntaxKind::*, SyntaxNode, SyntaxToken, first_significant,
    last_significant, significant_child_tokens,
};
use rowan::NodeOrToken;

use super::list::{is_arg_list, is_header_port};
use super::stmt::{is_empty_stmt, starts_on_new_line};
use super::{Writer, separation, significant_children};
use crate::align::Column;
use crate::doc::Doc;

impl Writer<'_> {
    /// Items one after another, each on lines of its own.
    pub(super) fn source_file(&mut self, file: &SyntaxNode) -> Doc {
        let items = self.items(&significant_children(file), &Doc::HardLine);
        Doc::concat([self.comments.head(), items])
    }

    /// A module, interface, program, package, class, function or task: its
    /// header on one line but for the lines `header` starts, its items
    /// indented below, and its end on a line of its own. A prototype is its
    /// header alone. `header` lays out what comes before the `;`, or says it
    /// does not know the shape.
    pub(super) fn scope(
        &mut self,
        scope: &SyntaxNode,
        header: impl FnOnce(&mut Self, &[SyntaxElement]) -> Option<Doc>,
    ) -> Doc {
        let children = significant_children(scope);
        let semicolon = children.iter().position(|it| it.kind() == SEMICOLON);
        let Some(semicolon) = semicolon else {
            return self.verbatim(scope);
        };
        let (head, rest) = children.split_at(semicolon);
        let (semicolon, rest) = rest.split_first().expect("a `;`");
        let shell = match rest.iter().position(|it| it.as_token().is_some()) {
            _ if rest.is_empty() => None,
            Some(end) if rest[end..].iter().all(|it| it.as_token().is_some()) => {
                Some(rest.split_at(end))
            }
            _ => return self.verbatim(scope),
        };
        let Some(header) = header(self, head) else {
            return self.verbatim(scope);
        };
        let rest = match shell {
            None => self.element(semicolon),
            // The `;` is the shell's, so that a comment after it is the body's.
            Some((body, end)) => self.shell(std::slice::from_ref(semicolon), body, end),
        };
        Doc::concat([header, rest])
    }

    /// `specify` or `table`, what it holds indented below, and `endspecify`
    /// or `endtable`.
    pub(super) fn keyword_block(&mut self, block: &SyntaxNode) -> Doc {
        let children = significant_children(block);
        match &children[..] {
            [open, items @ .., close]
                if open.as_token().is_some()
                    && close.as_token().is_some()
                    && items.iter().all(|it| it.as_node().is_some()) =>
            {
                self.shell(&children[..1], items, &children[children.len() - 1..])
            }
            _ => self.verbatim(block),
        }
    }

    /// A path on one line, its polarity against the arrow, as in `(a +=> y)`
    /// and `(a -*> y)`. A `+` apart from `=>` or `:` stays apart, since
    /// together they are read as `+=` and `>`, or as `+:`.
    pub(super) fn specify_path(&mut self, path: &SyntaxNode) -> Doc {
        let mut docs = Vec::new();
        let mut prev: Option<SyntaxElement> = None;
        for element in significant_children(path) {
            let polarity = prev.as_ref().is_some_and(|prev| {
                matches!(
                    (prev.kind(), element.kind()),
                    (PLUS_EQ | MINUS_EQ, GT) | (PLUS | MINUS, STAR_GT)
                )
            });
            if !polarity {
                docs.push(separation(prev.as_ref(), &element));
            }
            docs.push(self.element(&element));
            prev = Some(element);
        }
        Doc::concat(docs)
    }

    /// A row of a UDP's table, its symbols apart, each in a column of its
    /// own: the inputs, then after colons the current state and the output.
    pub(super) fn udp_entry(&mut self, entry: &SyntaxNode) -> Doc {
        let mut docs = Vec::new();
        for (column, element) in significant_children(entry).iter().enumerate() {
            if element.kind() == SEMICOLON {
                docs.push(self.element(element));
                continue;
            }
            if column > 0 {
                docs.push(Doc::Space);
            }
            docs.extend([self.element(element), Doc::Cell(column)]);
        }
        Doc::concat(docs)
    }

    /// `elements` with nothing between them, as an edge in a table, `(01)`.
    pub(super) fn unspaced(&mut self, elements: &[SyntaxElement]) -> Doc {
        Doc::concat(elements.iter().map(|element| self.element(element)))
    }

    /// A timing check, laid out as a call is, and its `;`.
    pub(super) fn timing_check(&mut self, check: &SyntaxNode) -> Doc {
        match &significant_children(check)[..] {
            [
                NodeOrToken::Token(name),
                NodeOrToken::Node(list),
                NodeOrToken::Token(semicolon),
            ] if is_arg_list(list, ARG) => {
                let name = self.token(name);
                let call = self.arguments(name, list);
                Doc::concat([call, self.token(semicolon)])
            }
            _ => self.verbatim(check),
        }
    }

    /// A header on one line, items indented below it, and an end on a line
    /// of its own. Neither `header` nor `end` is empty.
    pub(super) fn shell(
        &mut self,
        header: &[SyntaxElement],
        items: &[SyntaxElement],
        end: &[SyntaxElement],
    ) -> Doc {
        self.enclosed(header, items, end, &Doc::HardLine)
    }

    /// [`shell`](Self::shell), with `line` before each item and the end:
    /// laid out as a shell where it breaks.
    pub(super) fn enclosed(
        &mut self,
        header: &[SyntaxElement],
        items: &[SyntaxElement],
        end: &[SyntaxElement],
        line: &Doc,
    ) -> Doc {
        let (last, header) = header.split_last().expect("a header");
        let mut docs = vec![self.spaced(header), separation(header.last(), last)];
        // A comment after the header on a line of its own is the first of the
        // body, so it is indented with it.
        let after = match last {
            NodeOrToken::Node(node) => {
                docs.push(self.node(node));
                Doc::nil()
            }
            NodeOrToken::Token(token) => {
                docs.push(self.token_text(token));
                self.comments.after(token)
            }
        };
        let closer = end.first().and_then(|it| it.as_token());
        docs.extend([
            Doc::indent(Doc::concat([after, self.items(items, line)])),
            line.clone(),
            closer.map_or_else(Doc::nil, blank_line_before),
            self.spaced(end),
        ]);
        Doc::concat(docs)
    }

    /// Each of `elements` on lines of its own, and each run of consecutive
    /// declarations of one kind, of `assign`s, or of procedural assignments
    /// a table. So is each run of other items that take a line or
    /// so, such as calls, whose only column is the comment after them; an item
    /// with a body ends it. A comma stays on the line of the item before it,
    /// and in its table; any other token would be stray. Each item starts
    /// with `line`, which breaks it from what is before it.
    pub(super) fn items(&mut self, elements: &[SyntaxElement], line: &Doc) -> Doc {
        if let Some(arg) = elements
            .iter()
            .filter(|it| it.kind() == ARG)
            .filter_map(SyntaxElement::as_node)
            .find(|arg| super::connection_dot(arg).is_some())
            && super::is_connection(arg)
            && let Some(scope) = arg.parent()
        {
            return self.connection_rows(elements, super::comma_first(&scope));
        }
        // A single item without a table can go straight to its layout rule.
        // In particular, nested scopes need no frame for building runs.
        if let [element @ NodeOrToken::Node(item)] = elements
            && run_of(element).is_none()
        {
            return self.item(item, line, Self::layout);
        }
        if elements
            .windows(2)
            .any(|pair| pair.iter().all(is_alignment_if))
        {
            return self.items_with_adjacent_ifs(elements, line);
        }
        self.regular_items(elements, line)
    }

    fn items_with_adjacent_ifs(&mut self, elements: &[SyntaxElement], line: &Doc) -> Doc {
        Doc::concat(
            elements
                .chunk_by(|a, b| is_alignment_if(a) == is_alignment_if(b))
                .map(|group| {
                    if group.len() > 1 && is_alignment_if(&group[0]) {
                        self.adjacent_ifs(group, line)
                    } else {
                        self.regular_items(group, line)
                    }
                }),
        )
    }

    fn regular_items(&mut self, elements: &[SyntaxElement], line: &Doc) -> Doc {
        let mut docs = Vec::new();
        let ansi = ansi_ports(elements);
        let table = |(run, rows)| {
            let doc = Doc::concat(rows);
            if run == Run::Of(VAR_DECL) || (ansi && run == Run::Of(PORT)) {
                Doc::declaration_table(doc)
            } else {
                Doc::table(doc)
            }
        };
        // What the run is made of, and what it wrote.
        let mut run: Option<(Run, Vec<Doc>)> = None;
        let mut prev: Option<&SyntaxElement> = None;
        let same_line = Doc::nil();
        for (at, element) in elements.iter().enumerate() {
            // A branch among a list's entries may open with the comma after
            // the entry before it, which starts the line of its first entry,
            // unless it was written on a line of its own.
            let line = match (at, prev) {
                (1, Some(NodeOrToken::Token(comma)))
                    if comma.kind() == COMMA && !ends_line(comma) =>
                {
                    &same_line
                }
                _ => line,
            };
            let doc = match element {
                // A macro that stands for a statement is often written with a
                // `;` after it, which the grammar reads as a statement of its
                // own.
                NodeOrToken::Node(item)
                    if is_empty_stmt(item) && prev.is_some_and(|it| it.kind() == MACRO_CALL) =>
                {
                    self.node(item)
                }
                NodeOrToken::Node(item) if macro_declarator(item) => {
                    Doc::concat([Doc::Space, self.node(item)])
                }
                NodeOrToken::Node(item)
                    if item.kind() == MACRO_CALL
                        && item.next_sibling().as_ref().is_some_and(macro_declarator) =>
                {
                    self.item(item, line, |this, node| this.verbatim(node))
                }
                NodeOrToken::Node(item) => self.item(item, line, Self::layout),
                NodeOrToken::Token(comma) if comma.kind() == COMMA && at == 0 => {
                    Doc::concat([line.clone(), self.token(comma), Doc::Space])
                }
                // A list that stays on one line has a space after each comma.
                NodeOrToken::Token(comma) if comma.kind() == COMMA => {
                    if ansi
                        && prev.is_some_and(|it| it.kind() == PORT)
                        && let Some((Run::Of(PORT), rows)) = &mut run
                    {
                        rows.push(Doc::Mark(Column::PortComma));
                    }
                    Doc::concat([self.token(comma), Doc::Space])
                }
                // The `;` after a property is written after its last line.
                NodeOrToken::Token(semicolon) if semicolon.kind() == SEMICOLON => {
                    self.token(semicolon)
                }
                NodeOrToken::Token(token) => Doc::concat([Doc::HardLine, self.token(token)]),
            };
            // An item written as it was read has no cells to line up.
            let of = match element {
                NodeOrToken::Node(item) if skipped(item) => None,
                _ => run_of(element),
            };
            let joins = run.as_ref().is_some_and(|(run, _)| {
                of == Some(*run)
                    || matches!(element.kind(), COMMA | SEMICOLON)
                    || (*run == Run::Of(VAR_DECL)
                        && (element.kind() == MACRO_CALL
                            || element.as_node().is_some_and(|node| {
                                macro_declarator(node)
                                    || (is_empty_stmt(node)
                                        && prev.is_some_and(|it| it.kind() == MACRO_CALL))
                            })))
            });
            if !joins {
                if let Some(previous) = run.take() {
                    docs.push(table(previous));
                }
                run = of.map(|of| (of, Vec::new()));
            }
            match &mut run {
                Some((_, rows)) => rows.push(doc),
                None => docs.push(doc),
            }
            prev = Some(element);
        }
        if let Some(last) = run {
            docs.push(table(last));
        }
        Doc::concat(docs)
    }

    /// An item after `line`, on lines of its own if that breaks, and after an
    /// empty line if it had one. An attribute on it can ask for it to be
    /// written as it was read.
    pub(super) fn item(
        &mut self,
        item: &SyntaxNode,
        line: &Doc,
        layout: impl FnOnce(&mut Self, &SyntaxNode) -> Doc,
    ) -> Doc {
        let contents = self.item_contents(item, layout);
        self.item_row(item, line, contents)
    }

    /// Only the item itself can be skipped. Separators belong to the list.
    pub(super) fn item_contents(
        &mut self,
        item: &SyntaxNode,
        layout: impl FnOnce(&mut Self, &SyntaxNode) -> Doc,
    ) -> Doc {
        if skipped(item) {
            self.as_written(item).unwrap_or_else(Doc::nil)
        } else {
            layout(self, item)
        }
    }

    pub(super) fn item_row(&mut self, item: &SyntaxNode, line: &Doc, layout: Doc) -> Doc {
        let first = first_significant(item);
        let blank_line = first.as_ref().map_or_else(Doc::nil, blank_line_before);
        let layout = match first {
            Some(token) => self
                .regions
                .close_before_item(token.text_range().start().into(), layout),
            None => layout,
        };
        Doc::concat([
            line.clone(),
            self.comments.leading(item),
            blank_line,
            layout,
            self.comments.trailing(item),
        ])
    }

    fn adjacent_ifs(&mut self, elements: &[SyntaxElement], line: &Doc) -> Doc {
        let mut groups = IfTables::default();
        let rows = elements
            .iter()
            .filter_map(SyntaxElement::as_node)
            .map(|stmt| {
                self.item(stmt, line, |this, stmt| {
                    this.if_stmt(stmt, Some(&mut groups))
                })
            });
        let doc = Doc::concat(rows);
        Doc::table_groups(doc, groups.count)
    }
}

/// A direction or a type distinguishes an ANSI list from a list of names.
/// Subsequent ports can inherit both and still share the comma column.
fn ansi_ports(elements: &[SyntaxElement]) -> bool {
    elements
        .iter()
        .filter(|it| it.kind() == PORT)
        .filter_map(SyntaxElement::as_node)
        .find(|port| {
            port.children_with_tokens().any(|it| {
                matches!(it.kind(), INPUT_KW | OUTPUT_KW | INOUT_KW | TYPE_REF)
                    || it.kind().is_net_type()
            })
        })
        .is_some_and(is_header_port)
}

/// The parser can read a macro type and the rest of its declaration as
/// two siblings. Keep the opaque suffix on the same line as the call.
pub(crate) fn macro_declarator(node: &SyntaxNode) -> bool {
    node.kind() == VERBATIM
        && node
            .prev_sibling()
            .is_some_and(|prev| prev.kind() == MACRO_CALL)
        && last_significant(node).is_some_and(|token| token.kind() == SEMICOLON)
        && !node.text().contains_char('\n')
        && first_significant(node)
            .is_some_and(|token| matches!(token.kind(), IDENT | ESCAPED_IDENT | L_BRACK))
}

/// What a run of items that line up is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    /// Declarations of one kind, or `assign`s, in columns.
    Of(SyntaxKind),
    /// Assignment statements lined up on the start of the operator.
    Assign,
    /// Items of a line or so each, with a column for comments alone.
    Lines,
}

/// The run `element` can be a row of, if any.
fn run_of(element: &SyntaxElement) -> Option<Run> {
    let NodeOrToken::Node(item) = element else {
        return None;
    };
    match item.kind() {
        kind @ (VAR_DECL | PARAM_DECL | PORT | STRUCT_MEMBER | ENUM_VARIANT | CONTINUOUS_ASSIGN
        | PROCEDURAL_ASSIGN | BINS | DEFPARAM | UDP_ENTRY) => Some(Run::Of(kind)),
        EXPR_STMT if is_assignment(item) => Some(Run::Assign),
        EXPR_STMT => Some(Run::Lines),
        RETURN_STMT | DISABLE_STMT | IMPORT_DECL | MACRO_CALL | CONSTRAINT_EXPR | SOLVE_BEFORE
        | SPECIFY_PATH | TIMING_CHECK | PULSE_DECL => Some(Run::Lines),
        TYPEDEF
            if !item
                .children()
                .any(|it| matches!(it.kind(), ENUM_TYPE | STRUCT_TYPE | UNION_TYPE)) =>
        {
            Some(Run::Lines)
        }
        _ => None,
    }
}

fn is_alignment_if(element: &SyntaxElement) -> bool {
    element
        .as_node()
        .is_some_and(|item| item.kind() == IF_STMT && !skipped(item))
}

fn is_assignment(stmt: &SyntaxNode) -> bool {
    stmt.kind() == EXPR_STMT && stmt.first_child().is_some_and(|it| it.kind() == ASSIGNMENT)
}

pub(super) enum IfArm {
    /// Align both the end of the header and the assignment operator.
    Inline(usize),
    /// Align only the operator, or leave this body outside the table.
    Body(Option<usize>),
}

/// Assignment tables shared by compatible arms of neighboring ifs.
#[derive(Default)]
pub(super) struct IfTables {
    pub(super) count: usize,
    arms: [Option<(AssignmentRows, usize)>; 2],
}

impl IfTables {
    pub(super) fn new_group(&mut self) -> usize {
        let group = self.count;
        self.count += 1;
        group
    }

    /// Each `else if` continues the previous indented arm. An inline arm
    /// uses the chain's header column and interrupts the indented run.
    pub(super) fn chain_arm(&mut self, body: &SyntaxNode, inline: usize) -> IfArm {
        let rows = assignment_rows(body);
        let group = rows
            .filter(|&rows| rows == AssignmentRows::Indented)
            .map(|rows| self.group(rows, self.arms[0]));
        self.arms = [group, None];
        match rows {
            Some(AssignmentRows::Inline) => IfArm::Inline(inline),
            _ => IfArm::Body(group.map(|(_, group)| group)),
        }
    }

    pub(super) fn for_statement(
        &mut self,
        then: &SyntaxNode,
        otherwise: Option<&SyntaxNode>,
    ) -> [IfArm; 2] {
        let rows = [assignment_rows(then), otherwise.and_then(assignment_rows)];
        if let [Some(then), Some(otherwise)] = rows
            && then == otherwise
        {
            let previous = self
                .arms
                .iter()
                .flatten()
                .copied()
                .find(|&(rows, _)| rows == then);
            let group = self.group(then, previous);
            self.arms = [Some(group); 2];
            return [group.1; 2].map(|id| IfArm::Body(Some(id)));
        }
        std::array::from_fn(|arm| {
            let group = rows[arm].map(|rows| self.group(rows, self.arms[arm]));
            self.arms[arm] = group;
            IfArm::Body(group.map(|(_, group)| group))
        })
    }

    fn group(
        &mut self,
        rows: AssignmentRows,
        previous: Option<(AssignmentRows, usize)>,
    ) -> (AssignmentRows, usize) {
        match previous {
            Some((before, group)) if before == rows => (rows, group),
            _ => (rows, self.new_group()),
        }
    }
}

/// Assignment indentation relative to the header.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AssignmentRows {
    Inline,
    Indented,
}

fn assignment_rows(body: &SyntaxNode) -> Option<AssignmentRows> {
    if skipped(body) {
        return None;
    }
    match body.kind() {
        EXPR_STMT if is_assignment(body) => Some(if starts_on_new_line(body) {
            AssignmentRows::Indented
        } else {
            AssignmentRows::Inline
        }),
        BLOCK if first_significant(body)?.kind() == BEGIN_KW => {
            let mut rows = body
                .children()
                .filter(|row| row.kind() != ATTRIBUTES)
                .peekable();
            rows.peek()?;
            rows.all(|row| is_assignment(&row) && !skipped(&row))
                .then_some(AssignmentRows::Indented)
        }
        _ => None,
    }
}

/// An empty line if the input has one right before `token`.
///
/// Comments before it carry their own separation, so only the whitespace
/// between the last of them and the token is read.
pub(super) fn blank_line_before(token: &SyntaxToken) -> Doc {
    match token.prev_token() {
        Some(space) if space.kind() == WHITESPACE && space.text().matches('\n').count() > 1 => {
            Doc::BlankLine
        }
        _ => Doc::nil(),
    }
}

/// Whether the input breaks its line right after `token`.
fn ends_line(token: &SyntaxToken) -> bool {
    token
        .next_token()
        .is_some_and(|space| space.kind() == WHITESPACE && space.text().contains('\n'))
}

/// Whether `item` carries `(* astli_fmt_skip *)`. An attribute, rather than a
/// comment, is part of the item, so it cannot come loose from it when lines
/// move.
pub(crate) fn skipped(item: &SyntaxNode) -> bool {
    has_attribute(item, "astli_fmt_skip")
}

pub(crate) fn has_attribute(item: &SyntaxNode, attribute: &str) -> bool {
    let specs = (item.children().filter(|it| it.kind() == ATTRIBUTES)).flat_map(|attributes| {
        attributes
            .children()
            .filter(|it| it.kind() == ATTRIBUTE_SPEC)
    });
    specs.into_iter().any(|spec| {
        significant_child_tokens(&spec)
            .next()
            .is_some_and(|name| name.text() == attribute)
    })
}
