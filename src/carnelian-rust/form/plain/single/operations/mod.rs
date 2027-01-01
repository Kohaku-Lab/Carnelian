//! The words in a template that depend on the types or the operation's other arguments.

mod edits;
mod identity;
mod kinds;
mod lent;
mod questions;

use crate::contracts::Use;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, StmtKind};
use crate::form::words::Words;
use crate::homes::{Held, Home, Want};
use crate::layout;
use crate::steps::{Does, Line, Slot};
use crate::types::builtins::Function;
use crate::types::Type;

impl Plain<'_> {
    /// A word for this line, or one of its arguments.
    pub(super) fn word(
        &mut self,
        word: &str,
        at: Option<usize>,
        line: &Line,
        does: &Does,
        args: &[Slot],
        into: Option<Slot>,
    ) -> Expr {
        if let Some(at) = at {
            return self.argument_word(word, does, args[at]);
        }
        let body = self.body;
        let all = |this: &mut Self| {
            args.iter().map(|&slot| (&body.slots[slot].ty, this.written(slot))).collect()
        };

        match (word, does) {
            ("compare", Does::Compare(op)) => self.comparison(*op, args[0], args[1]),
            ("contains", _) => self.contains_item(args[0], args[1]),
            ("join", _) => self.joined(line, args[0], args[1]),
            ("variant", Does::IsVariant(name)) => self.is_variant(args[0], name),
            ("as", _) => {
                let Some(into) = into else { return self.no_rust("conversion without a result") };
                let x = self.given(line, 0);
                let source = &body.slots[args[0]];
                let target = &body.slots[into].ty;
                if matches!(source.kind, crate::steps::Kind::Error(_))
                    && target.error_family().is_some()
                {
                    let names = self.errors_in(args[0]);
                    return self.as_above(&names[0], target.key().unwrap(), x);
                }
                self.converted_slot(x, &source.ty, target)
            }

            ("stored", _) => match into {
                Some(into) => Expr::name(&layout::stored(&body.slots[into].ty)),
                None => Expr::name("_"),
            },
            ("order", _) => self.order_of(does, args),
            ("candidates", _) if args.len() == 1 => self.examined(args[0]),
            ("candidates", _) => {
                let values =
                    (0..args.len()).map(|at| self.given_as(line, at, Want::Use(Use::Keep)));
                Expr::Array(values.collect()).borrow()
            }

            ("sort", Does::Order { by_keys, has_reverse }) => {
                self.sorted_items(line, args, *by_keys, *has_reverse)
            }
            ("slice", _) => self.slice(line, does, args),
            ("has_count", Does::HasCount(n)) => self.has_count(args[0], *n),
            ("options", Does::Options(reserved)) => self.options(args, reserved),

            ("print", Does::Builtin(function)) => {
                let values = all(self);
                self.written_by(|w| w.print(*function, values))
                    .unwrap_or_else(|| self.no_rust("missing print arguments"))
            }
            ("format", Does::Format(parts)) => {
                let values = all(self);
                self.written_by(|w| w.format(parts, values))
                    .unwrap_or_else(|| self.no_rust("mismatched format arguments"))
            }
            _ => self.no_rust(word),
        }
    }

    /// The order of a single collection's items, or of the separate arguments.
    fn order_of(&mut self, does: &Does, args: &[Slot]) -> Expr {
        let first = &self.body.slots[args[0]].ty;
        let item = match (first, args.len()) {
            _ if matches!(does, Does::Consider { .. }) => &self.body.slots[args[1]].ty,
            (Type::List(item), 1) => item.as_ref(),
            _ => first,
        };

        if matches!(
            does,
            Does::Builtin(Function::Max)
                | Does::Best { is_last: true }
                | Does::Consider { is_last: true }
        ) {
            return self.words().reverse_order(item);
        }
        self.words().order(item)
    }

    /// A fresh vector, using the first one's allocation when nobody else has it.
    fn joined(&mut self, line: &Line, left: Slot, right: Slot) -> Expr {
        let moved = self.homes.held[line.number][0].1 == Held::Move;
        let alone = matches!(self.homes.kinds[left], Home::Own | Home::Value);
        let first = if moved && alone {
            self.name(left)
        } else {
            self.note_together(left);
            self.inside(left).method("to_vec", vec![])
        };

        let name = self.names.fresh("joined");
        let start =
            StmtKind::Let { mutable: true, name: name.clone(), ty: None, value: Some(first) };
        let result = Expr::Name(name);
        self.note_together(right);
        let add = result.clone().method("extend_from_slice", vec![self.looked_at(right)]);
        let body = vec![self.at_hand(start), self.at_hand(StmtKind::Value(add))];
        Expr::block(body, result)
    }

    /// A single input to a template, already evaluated by the steps.
    fn argument_word(&mut self, word: &str, does: &Does, slot: Slot) -> Expr {
        let ty = &self.body.slots[slot].ty;
        let value = match word {
            "shown" | "repr" => self.written(slot),
            "hash" => self.examined(slot),
            _ => self.looked_at(slot),
        };
        match word {
            "shown" if matches!(does, Does::Builtin(Function::Input)) => value,
            "shown" => self.written_by(|w| w.shown(ty, value)),
            "repr" => self.written_by(|w| w.repr(ty, value)),
            "hash" => self.words().hash(ty, value),
            "truth" => self.words().truth(ty, value),

            "is" => match does {
                Does::IsInstance(target) => self.instance(slot, target),
                _ => self.no_rust("type test without a target"),
            },
            "times" => value.method("max", vec![Expr::Int(0)]).cast("usize"),
            "characters" => {
                let name = self.names.fresh("character");
                let test = value.method("contains", vec![Expr::name(&name)]);
                Expr::Closure { params: vec![format!("{name}: char")], value: Box::new(test) }
            }

            "parts" => match ty {
                Type::Tuple(parts) => self.tuple_parts(slot, parts),
                _ => self.no_rust("parts of a non-tuple"),
            },
            _ => self.no_rust(word),
        }
    }

    /// A display also asks for the representations of all the types that it reaches.
    fn written_by<T>(&mut self, make: impl FnOnce(&mut Words<'_>) -> T) -> T {
        let mut words = self.words();
        let value = make(&mut words);
        let shown = words.shown_types;
        self.shown_types.extend(shown);
        value
    }

    /// The typed words and the line where an operation may stop.
    fn words(&mut self) -> Words<'_> {
        let mut words = Words::new(self.program, self.helpers);
        words.line = self.places.line(self.span);
        words
    }

    /// A tuple with items of the same type, for `count` and `index`.
    fn tuple_parts(&self, slot: Slot, parts: &[Type]) -> Expr {
        let part = |(at, ty): (usize, &Type)| {
            let of = Box::new(self.name(slot));
            let field = Expr::Field { of, name: at.to_string() };
            if ty.is_plain() {
                field
            } else {
                field.method("clone", vec![])
            }
        };
        Expr::Array(parts.iter().enumerate().map(part).collect())
    }
}
