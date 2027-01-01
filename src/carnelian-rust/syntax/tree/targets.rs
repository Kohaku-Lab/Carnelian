//! Places and sequences that receive a value.

use crate::syntax::tree::{Expr, ExprKind, Name, Stmt, StmtKind};

/// A target in an assignment, a deletion, a loop, or a `with` item.
#[derive(Clone, Debug)]
pub enum Target {
    Name(Name),
    Place(Box<Expr>),
    Several(Vec<Target>),
    Rest(Box<Target>),
}

impl Target {
    /// The expressions evaluated to reach the destinations, in order.
    pub fn places(&self) -> Vec<&Expr> {
        match self {
            Self::Name(_) => Vec::new(),
            Self::Place(place) => vec![place],
            Self::Several(parts) => parts.iter().flat_map(Self::places).collect(),
            Self::Rest(inner) => inner.places(),
        }
    }

    /// Whether a sequence collects its remaining items.
    pub fn has_rest(&self) -> bool {
        match self {
            Self::Rest(_) => true,
            Self::Several(parts) => parts.iter().any(Self::has_rest),
            _ => false,
        }
    }

    /// Whether each leaf can bind its item directly.
    pub fn binds_names(&self) -> bool {
        match self {
            Self::Name(_) => true,
            Self::Several(parts) => parts.iter().all(Self::binds_names),
            Self::Place(_) | Self::Rest(_) => false,
        }
    }

    /// The place tree for assignment and deletion. Both kinds of brackets mean a sequence.
    pub fn place(self) -> Expr {
        let span = self.span();
        let kind = match self {
            Self::Name(name) => ExprKind::Name(name.text),
            Self::Place(place) => return *place,
            Self::Several(parts) => ExprKind::Tuple(parts.into_iter().map(Self::place).collect()),
            Self::Rest(inner) => return inner.place(),
        };
        Expr { kind, span }
    }

    /// Whether a nested sequence has its own remaining items.
    fn nested_rest(&self) -> bool {
        let Self::Several(parts) = self else { return false };
        parts.iter().any(|part| match part {
            Self::Rest(inner) => inner.has_rest(),
            other => other.has_rest(),
        })
    }

    /// The reads and checks for nested rest targets precede all writes to destinations.
    pub fn bind_input(self, value: Expr) -> Vec<Stmt> {
        let span = self.span();
        if !self.nested_rest() {
            return vec![Stmt { kind: self.assign(value), span }];
        }
        let (mut reads, mut writes) = (Vec::new(), Vec::new());
        self.stage(value, &mut reads, &mut writes);
        reads.extend(writes);
        reads
    }

    /// Saves every part in a private name for its own sequence or final assignment.
    fn stage(self, value: Expr, reads: &mut Vec<Stmt>, writes: &mut Vec<Stmt>) {
        let span = self.span();
        let Self::Several(parts) = self else {
            writes.push(Stmt { kind: self.assign(value), span });
            return;
        };

        let mut inputs = Vec::new();
        let mut next = Vec::new();
        for (i, part) in parts.into_iter().enumerate() {
            let text = format!("part.{}.{}.part{i}", span.start, reads.len());
            let input = Expr { span: part.span(), kind: ExprKind::Name(text.clone()) };
            let name = Self::Name(Name { text, span: part.span() });

            match part {
                Self::Rest(inner) => {
                    inputs.push(Self::Rest(Box::new(name)));
                    next.push((*inner, input));
                }
                other => {
                    inputs.push(name);
                    next.push((other, input));
                }
            }
        }

        reads.push(Stmt { kind: Self::Several(inputs).assign(value), span });
        for (target, input) in next {
            target.stage(input, reads, writes);
        }
    }

    /// Gives this target an input, regardless of where that input came from.
    pub fn assign(self, value: Expr) -> StmtKind {
        if self.nested_rest() {
            return StmtKind::Chain { targets: vec![self], value };
        }
        match self {
            Self::Name(name) => StmtKind::Assign { name, ty: None, value },
            Self::Several(ref parts) => {
                let rest = parts.iter().position(|part| matches!(part, Self::Rest(_)));
                StmtKind::Unpack { target: self.place(), rest, value }
            }
            _ => StmtKind::Put { place: self.place(), value },
        }
    }
}
