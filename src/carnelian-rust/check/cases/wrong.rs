//! Cases that are wrong.

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::check::sharing::Nodes;
use crate::diagnostics::Kind;
use crate::program::Case;
use crate::source::Span;
use crate::syntax::tree::{self, CaseKind};
use crate::types::Type;

impl Checker {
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
            found.nodes = Nodes::new();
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

        Case::Any
    }
}
