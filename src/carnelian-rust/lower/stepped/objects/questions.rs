//! What is asked before something moves that a name may stand for.

use crate::lower::forms::Expr;
use crate::lower::plan::Question;
use crate::lower::stepped::Stepped;
use crate::steps::{Does, Slot};
use crate::types::builtins::Method;
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The question that goes before a change of something with things right inside of it.
    pub fn asks(&self, what: &'static str, about: Vec<Expr>) -> Option<Question> {
        let line = self.low.stop_at(self.span).trim_end_matches(": ").to_owned();
        Some(Question { what, about, line })
    }

    /// The same for what a call does. Nothing is asked where nothing moves.
    pub fn question(&self, does: &Does, args: &[Slot]) -> Option<Question> {
        let at = |place: usize| Expr::Name(self.name(args[place]));
        let is_dict = matches!(self.body.slots[*args.first()?].ty, Type::Dict(..));

        match does {
            Does::Part(Method::Append) => None,
            Does::Part(Method::Pop) | Does::Delete if is_dict => {
                self.asks("key", vec![self.looked_at(args[1])])
            }

            Does::Part(Method::Pop) if args.len() == 1 => {
                self.asks("from_item", vec![Expr::Int(-1)])
            }
            Does::Part(Method::Pop | Method::Insert) | Does::Delete => {
                self.asks("from_item", vec![at(1)])
            }
            _ => self.asks("anything", Vec::new()),
        }
    }
}
