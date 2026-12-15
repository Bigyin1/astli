//! Expressions.

use astli_syntax::{SyntaxKind, SyntaxKind::*, SyntaxNode, SyntaxToken};
use rowan::NodeOrToken;

use super::stmt::starts_on_new_line;
use super::{Writer, significant_children};
use crate::doc::Doc;

impl Writer<'_> {
    /// `min:typ:max`, written tight as a range in a dimension is.
    pub(super) fn min_typ_max(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        self.tightly(|this| Doc::concat(children.iter().map(|it| this.element(it))))
    }

    /// `{` and elements between commas, then `}`, packed as
    /// [`Writer::bracketed`] says.
    pub(super) fn concat_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        let plain = match &children[..] {
            [open, inner @ .., close] => {
                open.kind() == L_BRACE
                    && close.kind() == R_BRACE
                    && inner.iter().enumerate().all(|(at, it)| match at % 2 {
                        0 => it.as_node().is_some(),
                        _ => it.kind() == COMMA,
                    })
            }
            _ => false,
        };
        if !plain {
            return self.verbatim(expr);
        }
        let open = self.element(&children[0]);
        let close = self.element(&children[children.len() - 1]);
        self.bracketed(
            Doc::nil(),
            open,
            &children[1..children.len() - 1],
            close,
            true,
        )
    }

    /// `{`, a count and the concatenation it repeats, then `}`, all against
    /// each other; in an assignment pattern, the `'{` and `}` are the
    /// pattern's. The count is written as inside `[…]`, since `W - 1{a}`
    /// reads as if `1` were the count.
    pub(super) fn replication_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        let (open, count, concat, close) = match &children[..] {
            [
                open,
                NodeOrToken::Node(count),
                NodeOrToken::Node(concat),
                close,
            ] if open.kind() == L_BRACE && close.kind() == R_BRACE => {
                (Some(open), count, concat, Some(close))
            }
            [NodeOrToken::Node(count), NodeOrToken::Node(concat)] => (None, count, concat, None),
            _ => return self.verbatim(expr),
        };
        if concat.kind() != CONCAT_EXPR {
            return self.verbatim(expr);
        }
        let open = open.map_or_else(Doc::nil, |it| self.element(it));
        let count = self.tightly(|this| this.node(count));
        let concat = self.node(concat);
        let close = close.map_or_else(Doc::nil, |it| self.element(it));
        Doc::concat([open, count, concat, close])
    }

    /// An optional type, then `'{`, items between commas and `}`, laid out as
    /// [`Writer::bracketed`] says. Broken, it ends its line with `'{` and puts
    /// one item per line, a continuation in, as a struct's body is laid out:
    /// its items are usually a struct's fields. The corpus breaks patterns
    /// one per line 975 times to 122 packed, and after `'{` 761 to 336. The
    /// items are a table, so that their values line up as a struct's members
    /// do.
    pub(super) fn assignment_pattern(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        let open = usize::from(children.first().is_some_and(|it| it.as_node().is_some()));
        let plain = match &children[open..] {
            [brace, inner @ .., close] => {
                brace.kind() == APOSTROPHE_L_BRACE
                    && close.kind() == R_BRACE
                    && inner.iter().enumerate().all(|(at, it)| match at % 2 {
                        0 => it.kind() == PATTERN_ITEM,
                        _ => it.kind() == COMMA,
                    })
            }
            _ => false,
        };
        if !plain {
            return self.verbatim(expr);
        }
        let before = match open {
            1 => self.element(&children[0]),
            _ => Doc::nil(),
        };
        let brace = self.element(&children[open]);
        let close = self.element(&children[children.len() - 1]);
        Doc::table(self.bracketed(
            before,
            brace,
            &children[open + 1..children.len() - 1],
            close,
            false,
        ))
    }

    /// A value, or a key, `:` and a value, with no space before the `:` and
    /// the value lined up with the others of its pattern.
    pub(super) fn pattern_item(&mut self, item: &SyntaxNode) -> Doc {
        let children = significant_children(item);
        match &children[..] {
            [NodeOrToken::Node(value)] => self.node(value),
            [NodeOrToken::Node(key), colon, NodeOrToken::Node(value)] if colon.kind() == COLON => {
                Doc::concat([
                    self.node(key),
                    self.element(colon),
                    Doc::Cell(0),
                    Doc::Space,
                    self.node(value),
                ])
            }
            _ => self.verbatim(item),
        }
    }

    /// A base, `.` or `::`, and a member, with no space between, since they
    /// name one thing; nothing breaks there.
    pub(super) fn member(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        match &children[..] {
            [NodeOrToken::Node(_), op, NodeOrToken::Token(_)]
                if matches!(op.kind(), DOT | COLON_COLON) =>
            {
                Doc::concat(children.iter().map(|it| self.element(it)))
            }
            _ => self.verbatim(expr),
        }
    }

    /// A base and a select in `[…]`, with no space inside the brackets but
    /// one on either side of `+:` or `-:`, which would otherwise read as
    /// part of an operand.
    pub(super) fn index_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        let plain = match &children[..] {
            [NodeOrToken::Node(_), open, NodeOrToken::Node(_), close] => {
                open.kind() == L_BRACK && close.kind() == R_BRACK
            }
            [
                NodeOrToken::Node(_),
                open,
                NodeOrToken::Node(_),
                op,
                NodeOrToken::Node(_),
                close,
            ] => {
                open.kind() == L_BRACK
                    && matches!(op.kind(), COLON | PLUS_COLON | MINUS_COLON)
                    && close.kind() == R_BRACK
            }
            _ => false,
        };
        if !plain {
            return self.verbatim(expr);
        }
        let base = self.element(&children[0]);
        let select = self.tightly(|this| {
            let mut docs = Vec::new();
            for child in &children[1..] {
                let spaced = matches!(child.kind(), PLUS_COLON | MINUS_COLON);
                let space = || if spaced { Doc::Space } else { Doc::nil() };
                docs.extend([space(), this.element(child), space()]);
            }
            Doc::concat(docs)
        });
        let spaced = children[0].text_range().end() < children[1].text_range().start();
        let gap = if spaced && is_type_argument(expr) {
            Doc::Space
        } else {
            Doc::nil()
        };
        Doc::concat([base, gap, select])
    }

    /// A name or a literal, its tokens as they are, or the macro call that
    /// stands for it. One written with space inside, such as a sized literal
    /// split after its base, falls back, so that its pieces are not joined
    /// into something that lexes otherwise.
    pub(super) fn adjacent(&mut self, node: &SyntaxNode) -> Doc {
        let children = significant_children(node);
        if let [NodeOrToken::Node(call)] = &children[..] {
            return self.node(call);
        }
        let adjacent = children.windows(2).all(|pair| {
            pair[0]
                .as_token()
                .zip(pair[1].as_token())
                .is_some_and(|(prev, next)| prev.text_range().end() == next.text_range().start())
        });
        match adjacent && children.iter().all(|it| it.as_token().is_some()) {
            true => Doc::concat(children.iter().map(|it| self.element(it))),
            false => self.verbatim(node),
        }
    }

    /// A condition, `?`, a value and `:`, then what is chosen otherwise; a
    /// ternary there continues the chain, a priority mux. Broken, each
    /// condition's arm ends its line after its `:`, the arms and the final
    /// value aligned under the first. A chain the input broke stays broken,
    /// since that layout is what lets it go without parentheses.
    pub(super) fn ternary_expr(&mut self, expr: &SyntaxNode) -> Doc {
        // The arms' conditions, `?`, values and `:`, and the final value.
        let mut arms = Vec::new();
        let mut last = expr.clone();
        loop {
            let children = significant_children(&last);
            let [
                NodeOrToken::Node(condition),
                NodeOrToken::Token(question),
                NodeOrToken::Node(value),
                NodeOrToken::Token(colon),
                NodeOrToken::Node(otherwise),
            ] = &children[..]
            else {
                break;
            };
            if question.kind() != QUESTION || colon.kind() != COLON {
                break;
            }
            arms.push((
                condition.clone(),
                question.clone(),
                value.clone(),
                colon.clone(),
            ));
            last = otherwise.clone();
            if last.kind() != TERNARY_EXPR {
                break;
            }
        }
        // A ternary of another shape ends the chain as its final value.
        if arms.is_empty() {
            return self.verbatim(expr);
        }
        let broken = arms.iter().any(|(_, _, _, colon)| {
            colon
                .next_token()
                .is_some_and(|it| it.kind().is_trivia() && it.text().contains('\n'))
        });
        let separator = match (self.tight, broken) {
            (true, _) => Doc::Space,
            (false, true) => Doc::ExprLine,
            (false, false) => Doc::Line,
        };

        let mut docs = Vec::new();
        for (at, (condition, question, value, colon)) in arms.iter().enumerate() {
            // A nested arm's own comments are the chain's.
            if at > 0 {
                let arm = condition.parent().expect("a ternary");
                docs.push(self.comments.leading(&arm));
            }
            let split = !self.tight && starts_on_new_line(value);
            docs.extend([
                self.node(condition),
                Doc::Space,
                self.token(question),
                if split { Doc::ExprLine } else { Doc::Space },
            ]);
            let arm = Doc::concat([
                self.node(value),
                Doc::Space,
                self.token(colon),
                separator.clone(),
            ]);
            // A break after '?' alone need not force a second one after ':'.
            docs.push(if split && arms.len() == 1 {
                Doc::group(arm)
            } else {
                arm
            });
        }
        docs.push(self.node(&last));
        for (condition, ..) in arms.iter().skip(1).rev() {
            let arm = condition.parent().expect("a ternary");
            docs.push(self.comments.trailing(&arm));
        }
        Doc::group(Doc::align(Doc::concat(docs)))
    }

    /// A type or a size, `'`, and the expression in parentheses it casts, all
    /// against each other.
    pub(super) fn cast_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        match &children[..] {
            [NodeOrToken::Node(_), tick, NodeOrToken::Node(operand)]
                if tick.kind() == APOSTROPHE && operand.kind() == PAREN_EXPR =>
            {
                Doc::concat(children.iter().map(|it| self.element(it)))
            }
            _ => self.verbatim(expr),
        }
    }

    /// An operator against its operand, before or after it. One before keeps
    /// a space from an operand that starts with an operator too: `- -a` and
    /// `& &a` would run together into `--a` and `&&a`.
    pub(super) fn unary_expr(&mut self, expr: &SyntaxNode) -> Doc {
        match &significant_children(expr)[..] {
            [NodeOrToken::Node(operand), NodeOrToken::Token(op)] => {
                Doc::concat([self.node(operand), self.token(op)])
            }
            [NodeOrToken::Token(op), NodeOrToken::Node(operand)] => {
                let space = match operand.kind() {
                    UNARY_EXPR => Doc::Space,
                    _ => Doc::nil(),
                };
                Doc::concat([self.token(op), space, self.node(operand)])
            }
            _ => self.verbatim(expr),
        }
    }

    /// Keep the user's rows and let each row break further if needed.
    /// Only operators at the ends of lines take part in the column.
    pub(super) fn bin_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let Some(op) = operator(expr) else {
            return self.verbatim(expr);
        };
        let mut chain = Chain::default();
        self.chain(expr, op, &mut chain);
        chain.finish()
    }

    /// Gather a chain of related operators without crossing parentheses.
    ///
    /// A loop down the left operands, not recursion: `a | b | c` is
    /// `(a | b) | c`, a level per operator, and generated code chains
    /// hundreds of operands.
    fn chain(&mut self, expr: &SyntaxNode, op: SyntaxKind, chain: &mut Chain) {
        let mut links = Vec::new();
        let mut current = expr.clone();
        let mut leading = false;
        loop {
            let (lhs, token, rhs) = link(&current);
            let before = !self.tight && break_before(&token);
            let after = !self.tight && starts_on_new_line(&rhs);
            // Walking backwards leaves the first explicit break in charge
            // of any extra breaks the printer needs to fit the width.
            if before || after {
                leading = before;
            }
            links.push((current, token, rhs, before, after));
            if lhs.kind() == BIN_EXPR && operator(&lhs) == Some(op) {
                chain.row.push(self.comments.leading(&lhs));
                current = lhs;
            } else {
                chain.row.push(self.node(&lhs));
                break;
            }
        }
        chain.align |= !self.tight && links.len() > 1;
        for (at, (expr, token, rhs, before, after)) in links.into_iter().enumerate().rev() {
            if self.tight {
                if rhs.kind() == UNARY_EXPR {
                    chain
                        .row
                        .extend([Doc::Space, self.token(&token), Doc::Space]);
                } else {
                    chain.row.push(self.token(&token));
                }
            } else {
                chain.operator(self.token(&token), before, after, leading);
            }
            self.operand(&rhs, op, chain);
            if at > 0 {
                chain.row.push(self.comments.trailing(&expr));
            }
        }
    }

    fn operand(&mut self, operand: &SyntaxNode, op: SyntaxKind, chain: &mut Chain) {
        if operand.kind() == BIN_EXPR && operator(operand) == Some(op) {
            chain.row.push(self.comments.leading(operand));
            self.chain(operand, op, chain);
            chain.row.push(self.comments.trailing(operand));
        } else {
            chain.row.push(self.node(operand));
        }
    }

    /// An expression in parentheses, with no space inside them, or values
    /// between commas, as a delay's are. An event list with an edge falls
    /// back.
    pub(super) fn paren_expr(&mut self, expr: &SyntaxNode) -> Doc {
        let children = significant_children(expr);
        match &children[..] {
            [open, inner @ .., close]
                if open.kind() == L_PAREN
                    && close.kind() == R_PAREN
                    && matches!(inner, [] | [NodeOrToken::Node(_)])
                    && !inner.iter().any(|it| it.kind() == VERBATIM) =>
            {
                let connection = expr.parent().is_some_and(|arg| {
                    arg.kind() == ARG
                        && super::is_connection(&arg)
                        && super::connection_dot(&arg).is_some()
                });
                let mut docs = vec![self.element(open)];
                if let [NodeOrToken::Node(value)] = inner {
                    let doc = self.node(value);
                    docs.push(if !self.tight && starts_on_new_line(value) {
                        Doc::indent(Doc::indent(Doc::concat([Doc::ExprLine, doc])))
                    } else {
                        doc
                    });
                }
                if !self.tight && !inner.is_empty() && close.as_token().is_some_and(break_before) {
                    docs.push(Doc::ExprLine);
                } else if connection {
                    docs.push(Doc::Mark(crate::align::Column::ClosingParen));
                }
                docs.push(self.element(close));
                Doc::concat(docs)
            }
            // Delays, or the signals an event list names.
            [open, inner @ .., close]
                if open.kind() == L_PAREN
                    && close.kind() == R_PAREN
                    && inner.iter().enumerate().all(|(at, it)| match at % 2 {
                        0 => it.as_node().is_some_and(|it| it.kind() != VERBATIM),
                        _ => it.kind() == COMMA,
                    }) =>
            {
                let open = self.element(open);
                let close = self.element(close);
                self.bracketed(Doc::nil(), open, inner, close, true)
            }
            _ => self.verbatim(expr),
        }
    }
}

fn break_before(token: &SyntaxToken) -> bool {
    token
        .prev_token()
        .is_some_and(|it| it.kind() == WHITESPACE && it.text().contains('\n'))
}

#[derive(Default)]
struct Chain {
    rows: Vec<Doc>,
    row: Vec<Doc>,
    align: bool,
}

impl Chain {
    fn operator(&mut self, token: Doc, before: bool, after: bool, leading: bool) {
        if before {
            self.new_line();
        } else if leading && !after {
            self.row.push(Doc::Line);
        } else {
            if self.align {
                self.row.push(if after {
                    Doc::Cell(0)
                } else {
                    Doc::BreakCell(0)
                });
            }
            self.row.push(Doc::Space);
        }
        self.row.push(token);
        if after {
            self.new_line();
        } else {
            self.row.push(if before || leading {
                Doc::Space
            } else {
                Doc::Line
            });
        }
    }

    fn new_line(&mut self) {
        self.rows
            .push(Doc::group(Doc::Concat(std::mem::take(&mut self.row))));
        self.rows.push(Doc::ExprLine);
    }

    fn finish(mut self) -> Doc {
        let last = Doc::group(Doc::Concat(self.row));
        let doc = if self.rows.is_empty() {
            last
        } else {
            self.rows.push(last);
            Doc::Concat(self.rows)
        };
        Doc::align(if self.align { Doc::table(doc) } else { doc })
    }
}

/// The operator family used for layout. Additive and multiplicative
/// chains can mix operators of the same precedence.
fn operator(expr: &SyntaxNode) -> Option<SyntaxKind> {
    match &significant_children(expr)[..] {
        [
            NodeOrToken::Node(_),
            NodeOrToken::Token(op),
            NodeOrToken::Node(_),
        ] => Some(match op.kind() {
            MINUS => PLUS,
            SLASH | PERCENT => STAR,
            kind => kind,
        }),
        _ => None,
    }
}

/// The operands of a binary expression and the operator between them.
fn link(expr: &SyntaxNode) -> (SyntaxNode, SyntaxToken, SyntaxNode) {
    match &significant_children(expr)[..] {
        [
            NodeOrToken::Node(lhs),
            NodeOrToken::Token(token),
            NodeOrToken::Node(rhs),
        ] => (lhs.clone(), token.clone(), rhs.clone()),
        _ => unreachable!("`operator` checked the shape"),
    }
}

/// Whether `select`, a name and a range, could be a type with packed
/// dimensions, `nib_t [3:0]`, given as a parameter's value: there it
/// parses as a part-select of the name, as only the name's declaration
/// tells the two apart, and the space written before the `[` is all that
/// says which it is.
fn is_type_argument(select: &SyntaxNode) -> bool {
    let ranged = |node: &SyntaxNode| {
        let children = significant_children(node);
        children.len() == 6 && children[3].kind() == COLON
    };
    let named = significant_children(select)
        .first()
        .is_some_and(|it| matches!(it.kind(), NAME_REF | SCOPE_EXPR));
    if !named {
        return false;
    }
    // Every dimension after the first is a select of the one before.
    let mut value = select.clone();
    loop {
        if !ranged(&value) {
            return false;
        }
        match value.parent() {
            Some(parent)
                if parent.kind() == INDEX_EXPR && parent.first_child().as_ref() == Some(&value) =>
            {
                value = parent;
            }
            _ => break,
        }
    }
    let arg = match value.parent() {
        Some(paren) if paren.kind() == PAREN_EXPR => paren.parent(),
        parent => parent,
    };
    let list = arg.filter(|it| it.kind() == ARG).and_then(|it| it.parent());
    list.filter(|it| it.kind() == ARG_LIST)
        .and_then(|it| {
            std::iter::successors(it.prev_sibling_or_token(), |it| it.prev_sibling_or_token())
                .find(|it| !it.kind().is_trivia())
        })
        .is_some_and(|it| it.kind() == HASH)
}
