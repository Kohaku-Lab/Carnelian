//! Fixed length, retention and reentry checks for numerical array inputs.

use std::collections::{BTreeMap, BTreeSet};

use crate::program::{Expr, ExprKind, Function, Mode, Program, Stmt, StmtKind};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

/// A result per function and input. None as input asks only about reentry.
#[derive(Default)]
pub(super) struct Analysis {
    known: BTreeMap<(String, Option<usize>), Uses>,
}

/// The uses of an input which matter to a slice-specific body.
#[derive(Clone, Default)]
pub(super) struct Uses {
    aliases: BTreeSet<usize>,
    pub resize: Option<Span>,
    pub kept: bool,
    pub opaque: bool,
    pub helpers: BTreeSet<String>,
}

impl Analysis {
    /// Checks the body once per input. Recursive paths without a proof stay on lists.
    pub fn examine(&mut self, program: &Program, one: &Function, at: Option<usize>) -> Uses {
        let key = (one.name.clone(), at);
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        self.known.insert(key.clone(), Uses { opaque: true, ..Default::default() });

        let mut result = Uses::default();
        result.aliases.extend(at);
        loop {
            let count = result.aliases.len();
            result.aliases(&one.body);
            if result.aliases.len() == count {
                break;
            }
        }

        result.opaque = one.vars.iter().any(|v| v.ty.has(&foreign))
            || one.gives.has(&foreign)
            || !one.decorators.is_empty()
            || one.is_async
            || one.yields;
        result.lines(program, &one.body, self);
        self.known.insert(key, result.clone());
        result
    }
}

impl Uses {
    /// Whether the given expression holds this list rather than a number in it.
    fn holds(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Local(var) => self.aliases.contains(var),
            ExprKind::View(v) | ExprKind::Lend(v) | ExprKind::Own(v) | ExprKind::Give(v) => {
                self.holds(v)
            }
            _ => false,
        }
    }

    /// The underlying list for a replacement or deletion.
    fn changes_size(&self, place: &Expr, delete: bool) -> bool {
        match &place.kind {
            ExprKind::Index { of, .. } if delete => self.holds(of),
            ExprKind::Slice { of, .. } => self.holds(of),
            _ => self.holds(place),
        }
    }

    /// Follows aliases through a branch or loop, independently of source order.
    fn aliases(&mut self, lines: &[Stmt]) {
        for line in lines {
            if let StmtKind::Set { var, value, .. } = &line.kind {
                if self.holds(value) {
                    self.aliases.insert(*var);
                }
            }
            for block in line.blocks() {
                self.aliases(block);
            }
        }
    }

    /// Checks every path, including cleanup and exceptions.
    fn lines(&mut self, program: &Program, lines: &[Stmt], analysis: &mut Analysis) {
        for line in lines {
            match &line.kind {
                StmtKind::Rust(_) | StmtKind::Together(_) => self.opaque = true,
                StmtKind::Return(Some(value)) => self.kept |= self.holds(value),
                StmtKind::Set { var, value, is_first } if self.aliases.contains(var) => {
                    self.opaque |= !is_first || !self.holds(value);
                }

                StmtKind::Put { place, value } => {
                    self.kept |= self.holds(value);
                    if self.changes_size(place, false) {
                        self.resize.get_or_insert(line.span);
                    }
                }

                StmtKind::Delete(place) | StmtKind::Update { place, .. }
                    if self.changes_size(place, matches!(line.kind, StmtKind::Delete(_))) =>
                {
                    self.resize.get_or_insert(line.span);
                }
                _ => {}
            }

            for value in line.values() {
                value.walk(&mut |v| self.value(program, v, analysis));
            }
            for block in line.blocks() {
                self.lines(program, block, analysis);
            }
        }
    }

    /// A callback, opaque native operation or user destructor precludes a loan.
    fn value(&mut self, program: &Program, value: &Expr, analysis: &mut Analysis) {
        self.opaque |= value.ty.has(&foreign);
        match &value.kind {
            ExprKind::Rust(_)
            | ExprKind::Closure(_)
            | ExprKind::CallMethod { .. }
            | ExprKind::CallValue { .. }
            | ExprKind::CallStatic(_)
            | ExprKind::Acquire { .. }
            | ExprKind::Iterate(..)
            | ExprKind::ClassConst { .. } => self.opaque = true,
            ExprKind::Const(c) if c.lazy => self.opaque = true,

            ExprKind::Call { function, args, .. } => self.called(program, function, args, analysis),
            ExprKind::Method { method, of, .. } if self.holds(of) => {
                if !matches!(method, Method::Reverse | Method::Copy | Method::Count | Method::Index)
                {
                    self.resize.get_or_insert(value.span);
                }
            }

            ExprKind::Feed { of, .. } if self.holds(of) => {
                self.resize.get_or_insert(value.span);
            }
            ExprKind::Sort(sort) if self.holds(&sort.list) => {
                self.resize.get_or_insert(value.span);
            }

            ExprKind::Builtin { function, .. } if function.is_clone() => self.opaque = true,
            _ => self.kept |= self.stores(value),
        }
    }

    /// Only the produced value of a comprehension is stored, not its sources.
    fn stores(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Method {
                method: Method::Append | Method::Insert | Method::SetDefault,
                args,
                ..
            }
            | ExprKind::Fields { args, .. } => args.iter().any(|v| self.holds(v)),

            ExprKind::Comprehension(c) | ExprKind::SetComprehension(c) => self.holds(&c.element),
            ExprKind::DictComprehension(c) => self.holds(&c.value) || self.holds(&c.key),

            ExprKind::List(_)
            | ExprKind::Tuple(_)
            | ExprKind::Make { .. }
            | ExprKind::Some(_)
            | ExprKind::Variant { .. }
            | ExprKind::Dict(_)
            | ExprKind::Choice { .. } => value.children().iter().any(|one| self.holds(one)),
            _ => false,
        }
    }

    /// A helper must take the same loan and must not enter Python, even via other inputs.
    fn called(&mut self, program: &Program, name: &str, args: &[Expr], analysis: &mut Analysis) {
        let Some(f) = program.functions.iter().find(|f| f.name == name) else {
            self.opaque = true;
            return;
        };
        self.opaque |= analysis.examine(program, f, None).opaque;

        for (at, (arg, param)) in args.iter().zip(&f.params).enumerate() {
            if !self.holds(arg) {
                continue;
            }
            let nested = analysis.examine(program, f, Some(at));
            self.opaque |= nested.opaque || super::inputs::number(param).is_none();
            self.kept |= nested.kept || param.mode == Mode::Take;
            self.resize = self.resize.or(nested.resize);

            if param.mode == Mode::Mutable && !param.is_view {
                self.opaque = true;
            } else if param.mode == Mode::Mutable || !param.is_view {
                self.helpers.insert(name.to_owned());
            }
        }
    }
}

/// Types whose Rust operations or destructors need a separate proof.
fn foreign(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Rust(_)
            | Type::Function(_)
            | Type::Any(..)
            | Type::Iterator(_)
            | Type::Class(..)
            | Type::Enum(_)
            | Type::Param(_)
    )
}
