//! Region boundaries from standalone comments and the items they label.
//!
//! Estimate boundaries before layout and check them against any runs
//! the writer had to leave verbatim.

use std::{cell::OnceCell, ops::Range};

use astli_syntax::{
    SyntaxElement, SyntaxKind, SyntaxKind::*, SyntaxNode, SyntaxToken, first_significant,
};
use rustc_hash::FxHashMap;

use super::{Comment, Comments, Place, Written, offset};
use crate::doc::Doc;
use crate::verbatim::columns;

pub(crate) struct VerbatimRange {
    pub(crate) bytes: Range<usize>,
    pub(crate) hangs: bool,
}

/// Indexed once, since each declaration and region can query these runs.
struct VerbatimRanges {
    /// Starts in source order, paired with the furthest end reached so far.
    ends: Vec<(usize, usize)>,
    hanging: Vec<usize>,
}

impl VerbatimRanges {
    fn new(ranges: &[VerbatimRange]) -> Self {
        let mut ends: Vec<_> = ranges
            .iter()
            .map(|run| (run.bytes.start, run.bytes.end))
            .collect();
        ends.sort_unstable();
        let mut furthest = 0;
        for (_, end) in &mut ends {
            furthest = furthest.max(*end);
            *end = furthest;
        }
        let mut hanging: Vec<_> = ranges
            .iter()
            .filter(|run| run.hangs)
            .map(|run| run.bytes.start)
            .collect();
        hanging.sort_unstable();
        Self { ends, hanging }
    }

    fn contains(&self, at: usize) -> bool {
        let until = self.ends.partition_point(|&(start, _)| start <= at);
        self.ends[..until].last().is_some_and(|&(_, end)| at < end)
    }

    /// An end inside a run has nowhere to print. A hanging line can move
    /// left of the heading and introduce a new outdent on the next pass.
    fn blocks(&self, start: usize, end: usize) -> bool {
        let until = self.ends.partition_point(|&(at, _)| at < end);
        let hangs = self.hanging.partition_point(|&at| at < end);
        self.ends[..until].last().is_some_and(|&(_, at)| end < at)
            || self.hanging[..hangs].last().is_some_and(|&at| start < at)
    }
}

/// Boundaries by byte offset. A heading can also end a region above it.
#[derive(Default, PartialEq, Eq)]
pub(crate) struct Regions(FxHashMap<usize, RegionBoundary>);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct RegionBoundary {
    /// The first byte outside the region this heading opens.
    pub(super) end: Option<usize>,
    /// Regions that end before this token.
    pub(super) dedents: usize,
    /// End before the row can write padding for empty leading cells.
    before_item: bool,
}

impl RegionBoundary {
    pub(super) fn before(self, doc: Doc) -> Doc {
        if self.dedents == 0 {
            doc
        } else {
            Doc::concat([Doc::EndRegions(self.dedents), doc])
        }
    }
}

impl Regions {
    pub(crate) fn ranges(self) -> Vec<Range<usize>> {
        let mut spans: Vec<_> = self
            .0
            .into_iter()
            .filter_map(|(start, boundary)| Some(start..boundary.end?))
            .collect();
        spans.sort_unstable_by_key(|range| range.start);
        spans
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn boundary(&self, offset: usize) -> RegionBoundary {
        self.0.get(&offset).copied().unwrap_or_default()
    }

    fn add(&mut self, start: usize, end: usize, before_item: bool) {
        self.0.entry(start).or_default().end = Some(end);
        let boundary = self.0.entry(end).or_default();
        boundary.dedents += 1;
        boundary.before_item |= before_item;
    }

    pub(crate) fn close_before(&self, offset: usize, doc: Doc) -> Doc {
        let boundary = self.boundary(offset);
        if boundary.before_item {
            doc
        } else {
            boundary.before(doc)
        }
    }

    pub(crate) fn close_before_item(&self, offset: usize, doc: Doc) -> Doc {
        let boundary = self.boundary(offset);
        if boundary.before_item {
            boundary.before(doc)
        } else {
            doc
        }
    }
}

impl Comment {
    /// Before layout any independent comment may be written by a rule.
    fn independent(&self) -> bool {
        !self.continues && self.written.get() != Some(Written::Verbatim)
    }

    fn standalone(&self) -> bool {
        self.independent() && self.lines_before > 0
    }

    fn heading(&self) -> bool {
        self.standalone()
            && self.token.kind() == LINE_COMMENT
            && !self.token.text()[2..].trim().is_empty()
    }

    fn marked(&self) -> bool {
        self.token.kind() == LINE_COMMENT
            && self
                .token
                .text()
                .strip_prefix("//")
                .and_then(|text| text.trim_start_matches([' ', '\t']).strip_prefix('>'))
                .is_some_and(|text| text.starts_with([' ', '\t']) && !text.trim().is_empty())
    }

    fn indent(&self, source: &str) -> Option<usize> {
        let prefix = source[..offset(&self.token).start]
            .rsplit('\n')
            .next()
            .unwrap_or_default();
        prefix
            .bytes()
            .all(|byte| matches!(byte, b' ' | b'\t'))
            .then(|| columns(prefix) as usize)
    }
}

struct MarkedRegion {
    start: usize,
    end: usize,
    before_item: bool,
}

struct IndentedHeading {
    first_item: usize,
    reserved: bool,
    /// The first item after the heading that cannot join its group.
    limit: usize,
}

enum Boundary {
    Connection,
    Sibling,
    Delimiter,
    Heading(IndentedHeading),
}

#[derive(Default)]
struct Headings {
    marked: bool,
    indented: bool,
}

/// One direct child of a module, interface, package, list or branch and the
/// comments the formatter writes next to it.
struct Entry<'a> {
    token: SyntaxToken,
    reserved: bool,
    kind: SyntaxKind,
    region_kind: Option<SyntaxKind>,
    leading: &'a [Comment],
    trailing: &'a [Comment],
}

const ATTRIBUTE: &str = "astli_fmt_regions";

/// A file may start with a package or interface before its first module.
/// Only an attribute on the first unit or the first module can opt in.
fn infer_headings(root: &SyntaxNode, source: &str) -> bool {
    if !source.contains(ATTRIBUTE) {
        return false;
    }
    let mut units = root
        .descendants()
        .filter(|unit| matches!(unit.kind(), MODULE_DECL | INTERFACE_DECL | PACKAGE_DECL));
    let Some(first) = units.next() else {
        return false;
    };
    crate::rules::has_attribute(&first, ATTRIBUTE)
        || (first.kind() != MODULE_DECL
            && units
                .find(|unit| unit.kind() == MODULE_DECL)
                .is_some_and(|module| crate::rules::has_attribute(&module, ATTRIBUTE)))
}

impl Comments {
    pub(crate) fn may_have_regions(&self, source: &str) -> bool {
        source.contains(ATTRIBUTE) || self.comments.iter().any(Comment::marked)
    }

    /// A retry uses the same comment placements. Only independent comments
    /// can be boundaries, so a continuation never has to change places.
    pub(crate) fn prepare_layout(&mut self, regions: &Regions) {
        for comment in &mut self.comments {
            comment.written.set(None);
            comment.region = regions.boundary(offset(&comment.token).start);
            debug_assert!(!comment.continues || comment.region == RegionBoundary::default());
        }
    }

    pub(crate) fn regions(
        &self,
        root: &SyntaxNode,
        source: &str,
        verbatim: &[VerbatimRange],
    ) -> Regions {
        let infer = infer_headings(root, source);
        let mut scopes = FxHashMap::<_, Headings>::default();
        for comment in self.comments.iter().filter(|comment| comment.heading()) {
            let Place::Leading(item) = &comment.place else {
                continue;
            };
            let marked = comment.marked();
            if (infer || marked)
                && let Some(scope) = item.parent()
            {
                let headings = scopes.entry(scope).or_default();
                if marked {
                    headings.marked = true;
                } else {
                    headings.indented = true;
                }
            }
        }

        let verbatim = VerbatimRanges::new(verbatim);
        let mut regions = Regions::default();
        let mut explicit_headers = FxHashMap::default();
        let lines = OnceCell::<Vec<Line>>::new();
        let physical_lines = || {
            lines
                .get_or_init(|| source_lines(root, source).collect())
                .as_slice()
        };
        for (scope, headings) in scopes {
            let Some(owner) = section_owner(&scope) else {
                continue;
            };
            let indented = headings.indented
                && (!matches!(owner.kind(), PORT_LIST | PARAM_PORT_LIST)
                    || *explicit_headers
                        .entry(owner.clone())
                        .or_insert_with(|| explicit_header_rows(&owner)));
            if !headings.marked && !indented {
                continue;
            }
            let entries = self.entries(&scope, owner.kind(), &verbatim);
            let closer = next_branch(&scope);
            let mut marked = Vec::new();
            if headings.marked {
                Self::marked_in_scope(&entries, closer.as_ref(), source, &verbatim, &mut marked);
                marked.sort_unstable_by_key(|span| span.start);
                for span in &marked {
                    regions.add(span.start, span.end, span.before_item);
                }
            }
            if indented {
                Self::indented_in_scope(
                    &entries,
                    closer.as_ref(),
                    &marked,
                    &verbatim,
                    physical_lines,
                    &mut regions,
                );
            }
        }
        regions
    }

    fn entries(
        &self,
        scope: &SyntaxNode,
        owner: SyntaxKind,
        verbatim: &VerbatimRanges,
    ) -> Vec<Entry<'_>> {
        let comments = |range: Option<&Range<usize>>| {
            range.map_or(&[][..], |range| &self.comments[range.clone()])
        };
        let leading_commas = owner == ARG_LIST && crate::rules::comma_first(scope);
        let mut prefix = None;
        scope
            .children_with_tokens()
            .filter(|element| !element.kind().is_trivia())
            .filter_map(|element| {
                let token = element_token(&element)?;
                if owner == ARG_LIST
                    && element.kind() == COMMA
                    && crate::rules::prefixed_arg(&token).is_some()
                {
                    prefix = Some(token);
                    return None;
                }
                let reserved = leading_commas && element.kind() == ARG && prefix.is_none();
                let token = prefix.take().unwrap_or(token);
                let item = element.as_node();
                let leading = item.and_then(|item| self.leading.get(item));
                let trailing = match item {
                    Some(item) => self.trailing.get(item),
                    None => self.after.get(&token),
                };
                Some(Entry {
                    token,
                    reserved,
                    kind: element.kind(),
                    region_kind: item.and_then(|item| region_kind(owner, item, verbatim)),
                    leading: comments(leading),
                    trailing: comments(trailing),
                })
            })
            .collect()
    }

    fn indented_in_scope<'a>(
        entries: &[Entry<'_>],
        closer: Option<&SyntaxToken>,
        marked: &[MarkedRegion],
        verbatim: &VerbatimRanges,
        lines: impl FnOnce() -> &'a [Line],
        regions: &mut Regions,
    ) {
        let mut boundaries = FxHashMap::default();
        let mut limit = usize::MAX;
        let mut first_heading: Option<usize> = None;
        for entry in entries.iter().rev() {
            let at = offset(&entry.token).start;
            let boundary = if entry.kind == ARG {
                Boundary::Connection
            } else if entry.kind.is_node() {
                Boundary::Sibling
            } else {
                Boundary::Delimiter
            };
            boundaries.insert(at, boundary);
            boundaries.extend(
                entry
                    .trailing
                    .iter()
                    .filter(|it| it.standalone())
                    .map(|it| (offset(&it.token).start, Boundary::Sibling)),
            );
            for comment in entry.leading.iter().filter(|it| it.standalone()) {
                let start = offset(&comment.token).start;
                let boundary =
                    if entry.region_kind.is_some() && comment.heading() && !comment.marked() {
                        first_heading = Some(first_heading.map_or(start, |first| first.min(start)));
                        Boundary::Heading(IndentedHeading {
                            first_item: at,
                            reserved: entry.reserved,
                            limit,
                        })
                    } else {
                        Boundary::Sibling
                    };
                boundaries.insert(start, boundary);
            }
            if entry.kind.is_node() && entry.region_kind.is_none() {
                limit = at;
            }
        }
        let Some(first) = first_heading else {
            return;
        };
        if let Some(token) = closer.filter(|token| token.kind() == TICK_IDENT) {
            boundaries.insert(offset(token).start, Boundary::Delimiter);
        }
        let first = marked.first().map_or(first, |span| span.start.min(first));
        let last = *boundaries.keys().max().unwrap();
        let lines = lines();
        let mut lines = lines[lines.partition_point(|line| line.at < first)
            ..lines.partition_point(|line| line.at <= last)]
            .iter()
            .peekable();
        let mut marked = marked.iter().peekable();
        let mut sections: Vec<(usize, usize)> = Vec::new();
        let mut open: Vec<(&Line, &IndentedHeading)> = Vec::new();
        let mut close = |start: &Line, heading: &IndentedHeading, line: &Line| {
            if heading.first_item < line.at
                && line.at <= heading.limit
                && boundaries.contains_key(&line.at)
                && !verbatim.blocks(start.at, line.at)
            {
                regions.add(
                    start.at,
                    line.at,
                    matches!(boundaries.get(&line.at), Some(Boundary::Connection)),
                );
            }
        };
        while let Some(line) = lines.next() {
            // A marked section can contain unindented rows. Treat it as a
            // unit when comparing indentation with comments outside it.
            while sections.last().is_some_and(|&(end, _)| end <= line.at) {
                let (end, floor) = sections.pop().unwrap();
                for (start, heading) in open.drain(floor..).filter(|_| end == line.at) {
                    close(start, heading, line);
                }
            }
            let floor = sections.last().map_or(0, |&(_, floor)| floor);
            let first_closed =
                floor + open[floor..].partition_point(|&(start, _)| start.indent < line.indent);
            for (start, heading) in open.drain(first_closed..) {
                close(start, heading, line);
            }
            if let Some(Boundary::Heading(heading)) = boundaries.get(&line.at)
                && let Some(next) = lines.peek()
                && next.indent
                    > line.indent + usize::from(heading.reserved && next.at == heading.first_item)
                && matches!(
                    boundaries.get(&next.at),
                    Some(Boundary::Heading(_) | Boundary::Sibling | Boundary::Connection)
                )
            {
                open.push((line, heading));
            }
            if let Some(span) = marked.next_if(|span| span.start == line.at) {
                sections.push((span.end, open.len()));
            }
        }
        // A list can close on the last connection's line.
        if entries.last().is_some_and(|entry| entry.kind == R_PAREN) {
            for (start, heading) in open {
                close(
                    start,
                    heading,
                    &Line {
                        at: last,
                        indent: 0,
                    },
                );
            }
        }
    }

    fn marked_in_scope(
        entries: &[Entry<'_>],
        closer: Option<&SyntaxToken>,
        source: &str,
        verbatim: &VerbatimRanges,
        spans: &mut Vec<MarkedRegion>,
    ) {
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut previous = None;
        let mut last_item = 0;
        let mut close =
            |sections: std::vec::Drain<'_, (usize, usize)>, end, before_item, last_item| {
                spans.extend(sections.filter_map(|(start, _)| {
                    (start < last_item && !verbatim.blocks(start, end)).then_some(MarkedRegion {
                        start,
                        end,
                        before_item,
                    })
                }));
            };
        let mut entries = entries.iter().peekable();
        while let Some(entry) = entries.next() {
            if entry.kind == COMMA {
                continue;
            }
            let token = &entry.token;
            let at = offset(token).start;
            let leading = entry.leading;
            // Marked headings group declarations by kind.
            let kind = entry.region_kind.filter(|kind| {
                matches!(
                    kind,
                    PORT | PORT_DECL | PARAM_DECL | VAR_DECL | TYPEDEF | ARG
                )
            });
            // A blank before a heading is allowed. A blank after the last
            // heading or before an unlabelled row separates the declarations.
            let last_heading = leading
                .iter()
                .rposition(|it| it.standalone() && it.marked());
            let (through_last_heading, after_last_heading) =
                leading.split_at(last_heading.map_or(0, |index| index + 1));
            let blank = blank_before(token)
                || through_last_heading
                    .last()
                    .is_some_and(|it| it.lines_after > 1)
                || after_last_heading
                    .iter()
                    .any(|it| it.lines_before > 1 || it.lines_after > 1);
            if kind != previous || blank {
                let end = leading
                    .iter()
                    .find(|it| it.independent())
                    .map_or(at, |it| offset(&it.token).start);
                let before_item = end == at && matches!(entry.kind, PORT | PARAM_DECL | ARG);
                close(open.drain(..), end, before_item, last_item);
            }
            if kind.is_some() && !blank {
                // Comments after the last marker explain its first row and
                // stay inside the section, even at the marker's indentation.
                for comment in through_last_heading.iter().filter(|it| it.standalone()) {
                    let Some(indent) = comment.indent(source) else {
                        continue;
                    };
                    let start = offset(&comment.token).start;
                    let marked = comment.marked();
                    let first_closed = if marked {
                        open.partition_point(|&(_, depth)| depth < indent)
                    } else {
                        // An outdent among a stack of headings without a row
                        // ends its empty sections before the next heading.
                        open.partition_point(|&(start, depth)| start < last_item || depth < indent)
                    };
                    close(open.drain(first_closed..), start, false, last_item);
                    if marked {
                        open.push((start, indent));
                    }
                }
                last_item = at;
            }
            if entry.kind.is_node() && entries.peek().is_none_or(|next| next.kind != COMMA) {
                for heading in entry
                    .trailing
                    .iter()
                    .filter(|it| it.standalone() && it.marked())
                {
                    let Some(indent) = heading.indent(source) else {
                        continue;
                    };
                    let first_closed = open.partition_point(|&(_, depth)| depth < indent);
                    close(
                        open.drain(first_closed..),
                        offset(&heading.token).start,
                        false,
                        last_item,
                    );
                }
            }
            previous = kind;
        }
        if let Some(token) = closer {
            close(open.drain(..), offset(token).start, false, last_item);
        }
    }
}

fn next_branch(scope: &SyntaxNode) -> Option<SyntaxToken> {
    if scope.kind() != CONDITIONAL_BRANCH {
        return None;
    }
    std::iter::successors(
        scope.next_sibling_or_token(),
        SyntaxElement::next_sibling_or_token,
    )
    .find(|it| !it.kind().is_trivia())
    .as_ref()
    .and_then(element_token)
}

fn element_token(element: &SyntaxElement) -> Option<SyntaxToken> {
    match element {
        SyntaxElement::Node(node) => first_significant(node),
        SyntaxElement::Token(token) => Some(token.clone()),
    }
}

fn section_owner(scope: &SyntaxNode) -> Option<SyntaxNode> {
    let owner = scope
        .ancestors()
        .find(|node| !matches!(node.kind(), CONDITIONAL_BRANCH | CONDITIONAL_REGION))?;
    match owner.kind() {
        MODULE_DECL | INTERFACE_DECL | PACKAGE_DECL => Some(owner),
        ARG_LIST
            if owner
                .parent()
                .is_some_and(|node| matches!(node.kind(), INSTANCE | INSTANTIATION)) =>
        {
            Some(owner)
        }
        PORT_LIST | PARAM_PORT_LIST
            if owner
                .parent()
                .is_some_and(|node| matches!(node.kind(), MODULE_DECL | INTERFACE_DECL)) =>
        {
            Some(owner)
        }
        _ => None,
    }
}

fn blank_before(token: &SyntaxToken) -> bool {
    token.prev_token().is_some_and(blank_line)
}

fn blank_line(space: SyntaxToken) -> bool {
    space.kind() == WHITESPACE && space.text().matches('\n').count() > 1
}

/// A row that can move relative to an indentation-based heading.
fn region_kind(
    owner: SyntaxKind,
    item: &SyntaxNode,
    verbatim: &VerbatimRanges,
) -> Option<SyntaxKind> {
    let kind = item.kind();
    match (owner, kind) {
        // A non-ANSI declaration moves as one verbatim item. Its
        // region boundaries both fall outside that item.
        (MODULE_DECL | INTERFACE_DECL, PORT_DECL) => (!crate::rules::skipped(item)).then_some(kind),
        (MODULE_DECL | INTERFACE_DECL, VERBATIM) if crate::rules::macro_declarator(item) => {
            Some(kind)
        }
        (MODULE_DECL | INTERFACE_DECL, MACRO_CALL)
            if item
                .next_sibling()
                .as_ref()
                .is_some_and(crate::rules::macro_declarator) =>
        {
            Some(kind)
        }
        // The parser reads the optional `;` after a macro as a separate statement.
        (MODULE_DECL | INTERFACE_DECL, EXPR_STMT)
            if crate::rules::is_empty_stmt(item)
                && item
                    .prev_sibling()
                    .is_some_and(|prev| prev.kind() == MACRO_CALL) =>
        {
            Some(kind)
        }
        (ARG_LIST, ARG)
            if crate::rules::connection_dot(item)
                .is_some_and(|t| !verbatim.contains(offset(&t).start)) =>
        {
            Some(kind)
        }
        (PORT_LIST, PORT)
        | (PARAM_PORT_LIST, PARAM_DECL)
        | (PACKAGE_DECL, VAR_DECL | PARAM_DECL | TYPEDEF)
        | (
            MODULE_DECL | INTERFACE_DECL,
            VAR_DECL | PARAM_DECL | CONTINUOUS_ASSIGN | PROCEDURAL_BLOCK | MACRO_CALL,
        ) => {
            let token = item
                .children_with_tokens()
                .find(|it| !it.kind().is_trivia() && it.kind() != ATTRIBUTES)
                .as_ref()
                .and_then(element_token)?;
            (!verbatim.contains(offset(&token).start)).then_some(kind)
        }
        _ => None,
    }
}

/// A row with an inherited prefix can look deeper because of alignment.
/// Require written prefixes throughout the header, including in its branches.
fn explicit_header_rows(list: &SyntaxNode) -> bool {
    list.children().all(|node| match node.kind() {
        CONDITIONAL_REGION | CONDITIONAL_BRANCH => explicit_header_rows(&node),
        PORT | PARAM_DECL => {
            let prefixes = match node.kind() {
                PORT => &[INPUT_KW, OUTPUT_KW, INOUT_KW, REF_KW][..],
                _ => &[PARAMETER_KW, LOCALPARAM_KW],
            };
            node.children_with_tokens()
                .any(|element| prefixes.contains(&element.kind()))
        }
        _ => true,
    })
}

struct Line {
    at: usize,
    indent: usize,
}

/// The first token of each nonblank line. A line inside a token is part of
/// its text, so its indentation does not bound a region of siblings.
fn source_lines<'a>(root: &'a SyntaxNode, source: &'a str) -> impl Iterator<Item = Line> + 'a {
    let mut tokens = root
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| {
            !token.kind().is_trivia() || matches!(token.kind(), LINE_COMMENT | BLOCK_COMMENT)
        })
        .peekable();
    source
        .split_inclusive('\n')
        .scan(0, |offset, line| {
            let start = *offset;
            *offset += line.len();
            Some((start, line))
        })
        .filter_map(|(start, line)| {
            let text = line.trim_start_matches([' ', '\t']);
            let leading = line.len() - text.len();
            // These directives print at the margin even inside a region.
            let indent = match text.split_whitespace().next()? {
                "`ifdef" | "`ifndef" | "`elsif" | "`else" | "`endif" => 0,
                _ => columns(&line[..leading]) as usize,
            };
            Some((start + leading, indent))
        })
        .filter_map(move |(at, indent)| {
            while tokens.next_if(|token| offset(token).start < at).is_some() {}
            tokens.next_if(|token| offset(token).start == at)?;
            Some(Line { at, indent })
        })
}
