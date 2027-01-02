//! Cases that are wrong.

use std::mem::discriminant;

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Case, Role};
use crate::source::Span;
use crate::syntax::tree::{self, CaseKind};
use crate::syntax::write_value;
use crate::types::Type;

impl Checker {
    /// Checks that some case of a `match` has a value for what takes it.
    pub fn takes_something(
        &mut self,
        taker: Option<&tree::StmtKind>,
        arms: &[tree::Arm],
        subject: &tree::Expr,
    ) {
        let Some(taker) = taker else { return };
        let gives = |line: &tree::Stmt| discriminant(&line.kind) == discriminant(taker);
        if arms.is_empty() || arms.iter().any(|arm| arm.body.iter().any(gives)) {
            return;
        }

        let message = "every case leaves, so this has no value to give";
        let wrong = Diagnostic::new(Kind::Type, subject.span, message);
        let write = format!("match {}:", write_value(subject));
        self.found.push(wrong.or("begin the line with `match`", write));

        // The name is known below, so that this is said once.
        if let tree::StmtKind::Assign { name, .. } = taker {
            if self.meaning(&name.text).is_none() {
                let var = self.variable(&name.text, Type::Broken, Role::Local, name.span);
                self.name_var(name, var);
            }
        }
    }

    /// Says that a case cannot look into something, which another `match` can.
    pub fn not_yet(&mut self, span: Span, what: &str, write: String) {
        let message = format!("{what} is not there yet");
        self.wrong_type(span, message, "give it a name, and look at that", write);
    }

    /// A case that cannot be for a value of this type, which says `what` it is for.
    pub fn other_case(
        &mut self,
        case: &tree::Case,
        what: &str,
        ty: &Type,
        found: &mut Found,
    ) -> Case {
        let message = format!("this case is for {what}, and the value is {ty}");
        self.wrong(Kind::Type, case.span, message);
        self.nameless(case, found)
    }

    /// Lets the names in a case that is wrong mean something, so that nobody misses them.
    pub fn nameless(&mut self, case: &tree::Case, found: &mut Found) -> Case {
        for inner in case.children() {
            match &inner.kind {
                CaseKind::Rest(Some(name)) => {
                    self.found_name(name, &Type::Broken, found);
                }
                CaseKind::Rest(None) => {}
                _ => {
                    self.case(inner, &Type::Broken, found);
                }
            }
        }

        Case::Invalid
    }
}
