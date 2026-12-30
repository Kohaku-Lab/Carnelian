//! Splits whose pieces go straight into another operation.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::form::updates::finding::{Update, Updates};
use crate::steps::{Body, Does, Line, Make, Slot, Step};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// What takes the pieces, with a known nonempty separator and no limit on their number.
#[derive(Clone, Debug)]
pub(crate) enum Pieces {
    Joined(Slot, String, Result<Slot, String>),
    Count(Slot, u8),
}

impl Updates {
    /// An optional name for the pieces, used once, with no intervening operation.
    pub(super) fn pieces(&mut self, lines: &[Line], body: &Body, reads: &[usize]) -> Option<()> {
        let [literal, optional, split, rest @ ..] = lines else { return None };
        let Step::Call { does: Does::Part(Method::Split), args, into: Some(list) } = &split.step
        else {
            return None;
        };
        let [source, separator] = args.as_slice() else { return None };
        let Step::Make { into, what: Make::Some(part) } = &optional.step else { return None };
        let Step::Make { into: from, what } = &literal.step else { return None };
        if separator != into || from != part || [*part, *into, *list].iter().any(|i| reads[*i] != 1)
        {
            return None;
        }

        let (slot, rest) = match rest {
            [Line { step: Step::Name { place, into }, .. }, tail @ ..]
                if place.root == *list && place.path.is_empty() =>
            {
                if body.slots[*into].changes || reads[*into] != 1 {
                    return None;
                }
                (*into, tail)
            }
            _ => (*list, rest),
        };

        let (result, call, action) = consumer(rest, *source, slot, what, &body.slots[*source].ty)?;
        for step in lines.iter().take_while(|line| line.number <= call) {
            self.0.insert(step.number, Update::Absorbed);
        }
        // The source is borrowed at the split, not necessarily at the later call.
        self.0.insert(split.number, Update::Pieces(result, action));
        Some(())
    }
}

/// Replacing a separator or counting the fields between occurrences of one byte.
fn consumer(
    rest: &[Line],
    source: Slot,
    list: Slot,
    what: &Make,
    ty: &Type,
) -> Option<(Slot, usize, Pieces)> {
    let (call, more) = rest.split_first()?;
    let (call, literal) = match &call.step {
        Step::Make { into, what: Make::Text(text) } => (more.first()?, Some((*into, text))),
        _ => (call, None),
    };
    let Step::Call { into: Some(result), does, args } = &call.step else { return None };

    let action = match (ty, what, does, args.as_slice()) {
        (Type::Str, Make::Text(sep), Does::Part(Method::Join), [by, items])
            if !sep.is_empty() && *items == list =>
        {
            let by = match literal {
                Some((slot, text)) if slot == *by => Err(text.clone()),
                None => Ok(*by),
                _ => return None,
            };
            Pieces::Joined(source, sep.clone(), by)
        }

        (Type::Bytes, Make::Bytes(sep), Does::Builtin(Function::Len), [items])
            if *items == list && literal.is_none() =>
        {
            let [byte] = sep.as_slice() else { return None };
            Pieces::Count(source, *byte)
        }
        _ => return None,
    };
    Some((*result, call.number, action))
}

impl Plain<'_> {
    /// The single operation in place of building the list and using it.
    pub(super) fn pieces_value(&mut self, action: Pieces) -> Expr {
        match action {
            Pieces::Joined(text, sep, by) => {
                let args =
                    vec![Expr::Text(sep), by.map_or_else(Expr::Text, |slot| self.looked_at(slot))];
                self.inside(text).method("replace", args)
            }
            Pieces::Count(data, byte) => {
                let data = self.inside(data).method("iter", vec![]);
                let count = format!(".filter(|&&byte| byte == {byte}).count() as i64 + 1");
                Expr::Written(vec![Err(data), Ok(count)])
            }
        }
    }
}
