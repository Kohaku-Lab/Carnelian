//! Fills in the Rust that a contract has for an operation.

use crate::contracts::{Contract, Use};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::steps::{Does, Line, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// The Rust of an operation with the slots of a line in it.
    pub(super) fn filled(
        &mut self,
        contract: &Contract,
        line: &Line,
        (does, args): (&Does, &[Slot]),
        into: Option<Slot>,
    ) -> Expr {
        if let Some(letter) = self.letter_operation(does, args, into) {
            return letter;
        }
        self.names_helpers(contract.rust);
        let mut parts: Vec<Result<String, Expr>> = Vec::new();
        let mut rest = contract.rust;

        while let Some((before, behind)) = split(rest) {
            let (hole, after) = behind;
            if !before.is_empty() {
                parts.push(Ok(before));
            }
            let is_receiver = after.starts_with('.');
            parts.extend(self.hole(hole, is_receiver, contract, line, (does, args), into));
            rest = after;
        }
        if !rest.is_empty() {
            parts.push(Ok(unescaped(rest)));
        }

        match parts.as_slice() {
            [Err(only)] => only.clone(),
            _ => Expr::Written(parts),
        }
    }

    /// A single Unicode scalar can stay on the stack through the whole walk.
    fn letter_operation(&self, does: &Does, args: &[Slot], into: Option<Slot>) -> Option<Expr> {
        let &[of] = args else { return None };
        match does {
            Does::Walk | Does::WalkBack if self.sources.letters.contains(&into?) => {
                let chars = self.name(of).method("chars", vec![]);
                Some(if matches!(does, Does::WalkBack) {
                    chars.method("rev", vec![])
                } else {
                    chars
                })
            }

            Does::Part(crate::types::builtins::Method::IsAlnum)
                if self.sources.letters.contains(&of) =>
            {
                Some(self.name(of).method("is_alphanumeric", vec![]))
            }
            _ => None,
        }
    }

    /// What stands in a hole such as `{0}`, `{1|-1}` or `{line}`.
    fn hole(
        &mut self,
        hole: &str,
        is_receiver: bool,
        contract: &Contract,
        line: &Line,
        (does, args): (&Does, &[Slot]),

        into: Option<Slot>,
    ) -> Vec<Result<String, Expr>> {
        if hole == "line" {
            return vec![Err(self.places.line(self.span))];
        }
        if hole == "*" {
            return self.all(args);
        }

        let (hole, otherwise) = hole.split_once('|').map_or((hole, None), |(a, b)| (a, Some(b)));
        let (hole, word) = hole.split_once(':').map_or((hole, None), |(a, b)| (a, Some(b)));
        let sign = hole.chars().next().filter(|one| matches!(one, '&' | '?'));
        let number = hole.trim_start_matches(['&', '?']).parse::<usize>();
        let Ok(at) = number else {
            return vec![Err(self.word(hole, None, line, does, args, into))];
        };

        let Some(&slot) = args.get(at) else {
            let none = if sign == Some('?') { "None" } else { "()" };
            return vec![Ok(otherwise.unwrap_or(none).to_owned())];
        };
        if let Some(word) = word {
            return vec![Err(self.word(word, Some(at), line, does, args, into))];
        }

        vec![Err(match (sign, contract.use_of(at)) {
            (Some('&'), _) => self.key(slot),
            (Some(_), _) => self.maybe(slot),
            (None, Use::Change) if self.has_names(slot) => {
                let of = self.asked(slot, contract.moves, args);
                if is_receiver {
                    of
                } else {
                    Expr::BorrowMut(Box::new(of.deref()))
                }
            }

            (None, Use::Change) if is_receiver => self.inside_changed(slot),
            (None, Use::Look) if is_receiver => self.inside(slot),
            _ => self.given(line, at),
        })]
    }

    /// A reference to what a slot has, if it has anything, where Rust wants an `Option`.
    fn maybe(&mut self, slot: Slot) -> Expr {
        let Type::Maybe(inner) = &self.body.slots[slot].ty else {
            return match self.body.slots[slot].ty {
                Type::None => Expr::name("None::<&str>"),
                _ => Expr::call("Some", self.looked_at(slot)),
            };
        };

        let name = self.name(slot);
        match &**inner {
            ty if ty.is_plain() => name,
            Type::Str | Type::Bytes => name.method("as_deref", vec![]),
            _ => name.method("as_ref", vec![]),
        }
    }

    /// All arguments, as a list that is there only for this.
    fn all(&mut self, args: &[Slot]) -> Vec<Result<String, Expr>> {
        if let [only] = args {
            return vec![Err(self.looked_at(*only))];
        }
        let args = args.iter().map(|slot| self.another(*slot)).collect();
        vec![Err(Expr::Array(args).borrow())]
    }

    /// Notes the helpers that a text names.
    fn names_helpers(&mut self, rust: &str) {
        for part in rust.split("crn::").skip(1) {
            let end = part.find(|one: char| !one.is_alphanumeric() && one != '_');
            if let Some(helper) = Helper::named(&part[..end.unwrap_or(part.len())]) {
                self.needs(helper);
            }
        }

        if rust.contains(".join(") {
            self.needs(Helper::JoinText);
        }

        // Two of the methods of a checked int stand in files of their own.
        if rust.contains("crn::int(") {
            if rust.contains(".pow(") {
                self.needs(Helper::IntPower);
            }
            if rust.contains(" / ") || rust.contains(" % ") {
                self.needs(Helper::IntDivide);
            }

            if [" | ", " & ", " ^ ", " << ", " >> "].iter().any(|sign| rust.contains(sign)) {
                self.needs(Helper::IntBits);
            }
        }
    }
}

/// The text before the next hole, what is in the hole, and the text behind it. A brace of Rust stands twice, or
/// has a space behind it.
fn split(rust: &str) -> Option<(String, (&str, &str))> {
    let mut from = 0;

    loop {
        let at = from + rust[from..].find('{')?;
        let behind = &rust[at + 1..];
        let is_hole =
            behind.starts_with(|one: char| one.is_ascii_alphanumeric() || "*&?".contains(one));
        let end = behind.find('}').filter(|_| is_hole);

        match end {
            Some(end) => {
                return Some((unescaped(&rust[..at]), (&behind[..end], &behind[end + 1..])))
            }
            None => from = at + 1 + usize::from(behind.starts_with('{')),
        }
    }
}

/// A text in which braces that stand twice stand once.
fn unescaped(rust: &str) -> String {
    rust.replace("{{", "{").replace("}}", "}")
}
