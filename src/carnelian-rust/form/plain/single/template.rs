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
        let guarded;
        if self.places.file.python {
            guarded = match does {
                Does::TotalFloat => Some(versioned("{0}.0", rest)),
                _ => self.python_test(does, args).map(|test| guarded_value(does, &test, rest)),
            };
            rest = guarded.as_deref().unwrap_or(rest);
        }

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
                let letter = self.name(of);
                let result = letter.clone().method("is_alphanumeric", vec![]);
                if !self.places.file.python {
                    return Some(result);
                }

                Some(Expr::Written(vec![
                    Ok("(assert!(".into()),
                    Err(letter),
                    Ok(".is_ascii()), ".into()),
                    Err(result),
                    Ok(").1".into()),
                ]))
            }
            _ => None,
        }
    }

    /// CPython's lowest configurable decimal limit is 640 digits. 2^2126 is below 10^640.
    /// Check every field before formatting, including values created inside a helper.
    fn python_test(&self, does: &Does, args: &[Slot]) -> Option<String> {
        use crate::types::builtins::Function as F;
        if !matches!(does, Does::Builtin(F::Str | F::Repr) | Does::Format(_)) {
            return self.python_guard(does, args).map(str::to_owned);
        }

        let mut checks = Vec::new();
        for (i, &slot) in args.iter().enumerate() {
            let ty = &self.body.slots[slot].ty;
            if *ty == Type::BigInt {
                checks.push(format!("{{{i}}}.bits() <= 2126"));
            } else if ty.has(&|t| matches!(t, Type::BigInt | Type::Set(_))) {
                return Some("false".into());
            }
        }
        (!checks.is_empty()).then(|| checks.join(" && "))
    }

    /// Arguments have already been evaluated into slots. Guard before a dangerous allocation
    /// or an operation for which both runtimes can return different answers.
    fn python_guard(&self, does: &Does, args: &[Slot]) -> Option<&'static str> {
        use crate::syntax::tree::Op;
        use crate::types::builtins::{Function as F, Method as M};
        let first = &self.body.slots[*args.first()?].ty;
        let floats = matches!(first, Type::List(t) if **t == Type::Float);

        match does {
            // Comprehension temporaries include list(range(...)); named lists grow normally.
            Does::Part(M::Append) if self.body.slots[args[0]].name.is_none() => {
                Some("{0}.len() < 1048576")
            }
            Does::Repeat => Some("{0}.len().saturating_mul(({1}).max(0) as usize) <= 1048576"),
            Does::Compute(Op::Left | Op::Power) if *first == Type::BigInt => Some("{1} <= 1048576"),
            Does::Part(M::Center | M::Ljust | M::Rjust | M::Zfill) => Some("{1} <= 1048576"),
            Does::Part(M::ExpandTabs) if args.len() > 1 => {
                Some("{0}.len().saturating_mul(({1}).max(0) as usize) <= 1048576")
            }

            Does::Builtin(F::Int | F::BigInt) if *first == Type::Str => Some("{0}.len() <= 640"),
            Does::Builtin(F::Min | F::Max) if *first == Type::Float => {
                Some("{candidates}.iter().all(|n| !n.is_nan())")
            }
            Does::Builtin(F::Min | F::Max | F::Sorted) | Does::Best { .. } if floats => {
                Some("{0}.iter().all(|n| !n.is_nan())")
            }
            Does::Builtin(F::Sum) if floats => Some("!{0}.is_empty()"),

            Does::Part(
                M::Capitalize | M::Casefold | M::Swapcase | M::Title | M::Lower | M::Upper,
            ) if *first == Type::Str => Some("{0}.is_ascii()"),

            Does::Part(
                M::IsAlnum | M::IsAlpha | M::IsDigit | M::IsLower | M::IsSpace | M::IsUpper,
            ) if *first == Type::Str => Some("{0}.is_ascii()"),

            Does::Part(M::SplitLines | M::Strip | M::Lstrip | M::Rstrip | M::Split | M::Rsplit)
                if *first == Type::Str =>
            {
                Some("{0}.is_ascii()")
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

/// Only floating sums have a guard. Before 3.12 Python added these from left to right.
fn guarded_value(does: &Does, test: &str, value: &str) -> String {
    if matches!(does, Does::Builtin(crate::types::builtins::Function::Sum)) {
        let simple = "{0}.iter().fold(0.0_f64, |sum, x| sum + x)";
        return format!("(assert!({test}), {}).1", versioned(simple, value));
    }
    format!("(assert!({test}), {value}).1")
}

/// CPython started compensating sums of floats in 3.12, with or without a float seed.
fn versioned(simple: &str, corrected: &str) -> String {
    let older = "pyo3::Python::attach(|py| py.version_info().minor < 12)";
    format!("std::convert::identity(if {older} {{ {simple} }} else {{ {corrected} }})")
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
