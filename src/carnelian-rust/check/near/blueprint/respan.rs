//! Shifting and monotonically renumbering spans for copied ancestor classes and merged `__init__`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::check::checker::Checker;
use crate::check::near::BUILTIN;
use crate::program::CopiedSpan;
use crate::source::{SourceFile, Span};
use crate::syntax::tree::{visit_class, visit_stmt, Class, Expr, Name, Stmt, VisitMut};
use crate::types::builtins::Function;

/// Base byte offset for spans copied from foreign parent classes (larger than any file, below `FAR`).
const COPIED_BASE: usize = 1 << 28;

impl Checker {
    /// Reserves a distinct shifted span range for one foreign ancestor copy and returns its offset.
    pub fn allocate_copied(&mut self, source: Arc<SourceFile>, class_span: Span) -> usize {
        let offset = self.next_copied.max(COPIED_BASE);
        let len = source.text.len();
        self.next_copied = offset + len + 64;
        self.copied_spans.push(CopiedSpan::Range { offset, len, source, class_span });
        offset
    }

    /// Resolves any span (own or previously shifted) back to its original `(SourceFile, Span)`.
    pub fn resolve_span(&self, span: Span) -> (Arc<SourceFile>, Span) {
        let copied = self.copied_spans.iter().find_map(|entry| entry.resolve_arc(span));
        copied.unwrap_or_else(|| (self.own_source.clone(), span))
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
    let base = checker.next_copied.max(COPIED_BASE);
    let mut pass = Renumber { checker, cursor: base, entries: BTreeMap::new(), starts: Vec::new() };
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
    /// Where the lines and values around this place start.
    starts: Vec<usize>,
}

impl Renumber<'_> {
    /// Records the original file and span for a newly assigned start position.
    fn record(&mut self, at: usize, orig: Span) {
        let resolved = self.checker.resolve_span(orig);
        self.entries.insert(at, resolved);
    }

    /// Gives a part that holds no other one its new span, `width` long.
    fn leaf(&mut self, span: &mut Span, width: usize) {
        self.enter(*span);
        self.leave(span, width);
    }

    /// Starts the new span of a line or a value, before those in it.
    fn enter(&mut self, span: Span) {
        self.record(self.cursor, span);
        self.starts.push(self.cursor);
        self.cursor += 1;
    }

    /// Ends the span that was started last, at least `width` long.
    fn leave(&mut self, span: &mut Span, width: usize) {
        if let Some(start) = self.starts.pop() {
            let end = self.cursor.max(start + width);
            self.cursor = end + 1;
            *span = Span::new(start, end);
        }
    }
}

impl VisitMut for Renumber<'_> {
    fn span(&mut self, span: &mut Span) {
        self.leaf(span, span.end - span.start);
    }

    fn name(&mut self, name: &mut Name) {
        self.leaf(&mut name.span, name.text.len());
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        self.enter(stmt.span);
    }

    fn leave_stmt(&mut self, stmt: &mut Stmt) {
        self.leave(&mut stmt.span, 1);
    }

    fn expr(&mut self, expr: &mut Expr) {
        self.enter(expr.span);
    }

    fn leave_expr(&mut self, expr: &mut Expr) {
        let width = expr.name().map_or(1, str::len);
        self.leave(&mut expr.span, width);
    }
}
