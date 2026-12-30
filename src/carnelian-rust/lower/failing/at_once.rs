//! A `try` around one call, which a `match` says without a label.

use crate::lower::forms::{Arm, Expr, Stmt, StmtKind};
use crate::program;
use crate::source::Span;
use crate::types::Type;

/// Whether a `match` can take the only call of these lines. It keeps what the call was made with until the end of its
/// last arm, which something of a crate, such as a lock, could wait for.
pub fn keeps_nothing(lines: &[program::Stmt]) -> bool {
    let [line] = lines else {
        return false;
    };

    let mut keeps = false;
    for value in line.values() {
        value.walk(&mut |one| {
            let is_named = matches!(one.kind, program::ExprKind::Local(_));
            keeps |= !is_named && one.ty.has(&|ty| matches!(ty, Type::Rust(_)));
        });
    }
    !keeps
}

/// The only call in the block `tried` with the arm for when it does not fail, and where it stands.
pub struct OneCall {
    call: Expr,
    done: Arm,
    span: Span,
}

impl OneCall {
    /// Finds it, if the block holds nothing else.
    pub fn of(tried: &Expr) -> Option<Self> {
        let Expr::Labelled { label, body, end } = tried else {
            return None;
        };
        let [Stmt { kind, span }] = &body[..] else {
            return None;
        };

        let (call, gives, done) = done(kind, label, end.is_some())?;
        let pattern = match (gives, &done) {
            (false, _) => "Ok(())",
            (true, None) => "Ok(_)",
            (true, Some(_)) => "Ok(value)",
        };
        let body = done.into_iter().map(|kind| Stmt { kind, span: *span }).collect();
        let done = Arm { pattern: pattern.to_owned(), guard: None, body };
        Some(Self { call, done, span: *span })
    }

    /// `match call { Ok(value) => ..., Err(error) => failed }`
    pub fn matched(self, error: &str, failed: Vec<Stmt>) -> StmtKind {
        let failed = Arm { pattern: format!("Err({error})"), guard: None, body: failed };
        let arms = vec![self.done, failed];
        StmtKind::Match { takes: None, subject: self.call, arms, at: Some(self.span) }
    }
}

/// The call in a line, whether it gives a value, and what is done with that. The error of the call has to leave the
/// block as it is, in a `Some` if the block may come to its end.
fn done(line: &StmtKind, label: &str, is_some: bool) -> Option<(Expr, bool, Option<StmtKind>)> {
    let call = |one: &Expr| {
        let Expr::OrLeave { value, gives, ways } = one else {
            return None;
        };
        let [(error, Expr::Leave { label: to, value: Some(left) })] = &ways[..] else {
            return None;
        };

        let left = match &**left {
            Expr::Call { function, args } if is_some && function == "Some" => args.first()?,
            left if !is_some => left,
            _ => return None,
        };
        let is_it = to == label && matches!(left, Expr::Name(name) if name == error);
        is_it.then(|| ((**value).clone(), *gives))
    };

    let given = Expr::name("value");
    let (call, gives, done) = match line {
        StmtKind::Return(Some(Expr::Call { function, args })) if function == "Ok" => {
            let (made, gives) = call(args.first()?)?;
            (made, gives, Some(StmtKind::Return(Some(Expr::call("Ok", given)))))
        }
        StmtKind::Return(Some(one)) => {
            let (made, gives) = call(one)?;
            (made, gives, Some(StmtKind::Return(Some(given))))
        }

        StmtKind::Assign { place, value } => {
            let (made, gives) = call(value)?;
            (made, gives, Some(StmtKind::Assign { place: place.clone(), value: given }))
        }
        StmtKind::Value(one) | StmtKind::Unused(one) => {
            let (made, gives) = call(one)?;
            (made, gives, None)
        }
        _ => return None,
    };
    (gives || done.is_none()).then_some((call, gives, done))
}
