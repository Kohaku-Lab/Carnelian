//! Shifting and monotonically renumbering spans for copied ancestor classes and merged `__init__`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::check::checker::Checker;
use crate::check::near::{bare_builtin, BUILTIN};
use crate::program::CopiedSpan;
use crate::source::{SourceFile, Span};
use crate::syntax::tree::{
    visit_class, visit_stmt, Case, Class, Expr, ExprKind, Name, Stmt, VisitMut,
};
use crate::types::builtins::Function;
use crate::types::Type;

/// Base byte offset for spans copied from foreign parent classes (larger than any file, below `FAR`).
const COPIED_BASE: usize = 1 << 28;

impl Checker {
    /// Reserves a distinct shifted span range for one foreign ancestor copy and returns its offset.
    pub fn allocate_copied(&mut self, source: Arc<SourceFile>, class_span: Span) -> usize {
        if self.next_copied < COPIED_BASE {
            self.next_copied = COPIED_BASE;
        }
        let offset = self.next_copied;
        let len = source.text.len();
        self.next_copied += len + 64;
        self.copied_spans.push(CopiedSpan::Range { offset, len, source, class_span });
        offset
    }

    /// Resolves any span (own or previously shifted) back to its original `(SourceFile, Span)`.
    pub fn resolve_span(&self, span: Span) -> (Arc<SourceFile>, Span) {
        self.copied_spans.iter().find_map(|entry| entry.resolve_arc(span)).unwrap_or_else(|| {
            let own = self.own_source.clone().unwrap_or_else(|| Arc::new(SourceFile::new("", "")));
            (own, span)
        })
    }

    /// Whether `span` belongs to a foreign class method copied into this file.
    pub fn is_copied_span(&self, span: Span) -> bool {
        self.copied_spans.iter().any(|one| match one {
            CopiedSpan::Range { offset, len, .. } => {
                span.start >= *offset && span.start <= *offset + *len
            }
            CopiedSpan::Mapped { .. } => false,
        })
    }

    /// Returns the built-in function this name refers to (always when prefixed with `builtin::`,
    /// otherwise only when not shadowed by a local or module-level item).
    pub fn builtin_named(&self, name: &str) -> Option<Function> {
        if let Some(bare) = name.strip_prefix(BUILTIN) {
            return Function::named(bare);
        }
        let is_own = self.heads.contains_key(&self.full(name)) || self.taken.contains_key(name);
        (!self.names.contains_key(name) && !is_own).then(|| Function::named(name)).flatten()
    }

    /// Returns the built-in type this name refers to, accepting `builtin::` prefixes.
    pub fn builtin_type_named(&self, name: &str) -> Option<Type> {
        Type::named(bare_builtin(name))
    }
}

/// Removes `super::module::` path prefixes from diagnostic text so users see short type names.
pub fn without_near_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = rest.find("super::") {
        out.push_str(&rest[..at]);
        rest = &rest[at + "super::".len()..];
        while let Some(sep) = rest.find("::") {
            if rest[..sep].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                rest = &rest[sep + 2..];
            } else {
                break;
            }
        }
    }

    out.push_str(rest);
    out
}

/// Shifts every span in a copied foreign class by `offset`.
pub fn shift_class(class: &mut Class, offset: usize) {
    /// Adds a fixed byte offset to every span in a tree.
    struct Shifter(usize);

    impl VisitMut for Shifter {
        fn span(&mut self, span: &mut Span) {
            span.start += self.0;
            span.end += self.0;
        }
    }

    let mut shifter = Shifter(offset);
    visit_class(class, &mut shifter);
}

/// Assigns strictly increasing spans in execution order to a merged `__init__` body and records
/// each node's original source file and span in `checker.copied_spans`.
pub fn renumber_merged(checker: &mut Checker, body: &mut [Stmt], class_span: Span) {
    let base = checker.next_copied.max(1 << 28);
    let mut pass = Renumber {
        checker,
        cursor: base,
        entries: BTreeMap::new(),
        stmt_starts: Vec::new(),
        expr_starts: Vec::new(),
    };
    body.iter_mut().for_each(|line| visit_stmt(line, &mut pass));

    let end = pass.cursor;
    let entries = pass.entries;
    checker.next_copied = end + 64;
    checker.copied_spans.push(CopiedSpan::Mapped { start: base, end, entries, class_span });
}

/// Pre/post-order visitor that assigns nested, strictly increasing spans while preserving origins.
struct Renumber<'a> {
    checker: &'a Checker,
    cursor: usize,
    entries: BTreeMap<usize, (Arc<SourceFile>, Span)>,
    stmt_starts: Vec<usize>,
    expr_starts: Vec<usize>,
}

impl Renumber<'_> {
    /// Records the original file and span for a newly assigned start position.
    fn record(&mut self, at: usize, orig: Span) {
        let resolved = self.checker.resolve_span(orig);
        self.entries.insert(at, resolved);
    }

    /// Allocates a leaf span of at least `width` bytes and records its origin.
    fn leaf(&mut self, span: &mut Span, width: usize) {
        let start = self.cursor;
        let end = start + width.max(1);
        self.cursor = end + 1;
        self.record(start, *span);
        *span = Span::new(start, end);
    }
}

impl VisitMut for Renumber<'_> {
    fn span(&mut self, span: &mut Span) {
        let width = span.end.saturating_sub(span.start).max(1);
        self.leaf(span, width);
    }

    fn name(&mut self, name: &mut Name) {
        self.leaf(&mut name.span, name.text.len());
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        let start = self.cursor;
        self.cursor += 1;
        self.record(start, stmt.span);
        self.stmt_starts.push(start);
    }

    fn leave_stmt(&mut self, stmt: &mut Stmt) {
        if let Some(start) = self.stmt_starts.pop() {
            let end = self.cursor.max(start + 1);
            self.cursor = end + 1;
            stmt.span = Span::new(start, end);
        }
    }

    fn expr(&mut self, expr: &mut Expr) {
        let start = self.cursor;
        self.cursor += 1;
        self.record(start, expr.span);
        self.expr_starts.push(start);
    }

    fn leave_expr(&mut self, expr: &mut Expr) {
        if let Some(start) = self.expr_starts.pop() {
            let min_width = match &expr.kind {
                ExprKind::Name(text) => text.len().max(1),
                _ => 1,
            };
            let end = self.cursor.max(start + min_width);
            self.cursor = end + 1;
            expr.span = Span::new(start, end);
        }
    }

    fn case(&mut self, case: &mut Case) {
        let width = case.span.end.saturating_sub(case.span.start).max(1);
        self.leaf(&mut case.span, width);
    }
}
