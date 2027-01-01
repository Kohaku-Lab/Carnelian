//! Standard library calls whose input selects a concrete signature.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::Choice;
use crate::program::Expr;
use crate::syntax::tree;
use crate::syntax::tree::{Arg, ExprKind};
use crate::types::Type;

/// The counter declaration, independent of the spelling at the import site.
const COUNTER: &str = "__crn_std::collections::Counter";

impl Checker {
    /// A shared iterator is advanced, unlike a list that is only read.
    pub fn sequence_call(&mut self, name: String, args: &[Arg]) -> (String, Option<Box<Expr>>) {
        if name.starts_with("__crn_std::itertools::") {
            let positional = args.iter().take_while(|a| a.name.is_none()).count();
            let named = |s| args.iter().any(|a| a.name.as_ref().is_some_and(|n| n.text == s));
            let custom = positional > 1 || named("func");

            let entry = match name.as_str() {
                "__crn_std::itertools::repeat" if args.len() == 1 => "_forever",
                "__crn_std::itertools::groupby" if positional > 1 || named("key") => "_groupby",
                "__crn_std::itertools::accumulate" if custom && named("initial") => "_starting",
                "__crn_std::itertools::accumulate" if custom => "_accumulate",
                "__crn_std::itertools::chain" if args.len() != 2 => "_lists",
                "__crn_std::itertools::zip_longest" if named("fillvalue") => "_filled",
                _ => return (name, None),
            };
            return (format!("__crn_std::itertools::{entry}"), None);
        }

        if name != "__crn_std::seq::reduce" {
            return (name, None);
        }

        let named = args.iter().find(|a| a.name.as_ref().is_some_and(|n| n.text == "items"));
        let Some(arg) = named.or_else(|| args.get(1)) else { return (name, None) };
        if matches!(arg.value.kind, ExprKind::List(_)) {
            return (name, None);
        }

        let items = self.value(&arg.value);
        let name = if matches!(items.ty, Type::Iterator(_)) {
            "__crn_std::seq::_reduce".to_owned()
        } else {
            name
        };
        (name, Some(Box::new(self.sequence(items))))
    }

    /// A library collection constructor reads its input; user list parameters still take lists.
    pub fn standard_input(
        &mut self,
        key: &(Option<String>, String),
        wanted: &Type,
        arg: &tree::Expr,
        choice: &Choice,
    ) -> Option<Expr> {
        if key.1.starts_with("__crn_std::itertools::") && matches!(wanted, Type::Iterator(_)) {
            return Some(self.iterator_input(&key.1, arg, wanted, choice));
        }
        if key.0.is_none()
            && key.1 == "__crn_std::collections::Deque"
            && matches!(wanted, Type::List(_))
        {
            return Some(self.read_items(arg, choice.knows(wanted).then_some(wanted)));
        }
        None
    }

    /// Read a source once. Lists get their own lazy walk, iterators retain their position.
    pub fn iterator_input(
        &mut self,
        function: &str,
        arg: &tree::Expr,
        wanted: &Type,
        choice: &Choice,
    ) -> Expr {
        let Type::Iterator(sig) = wanted else { return self.value(arg) };
        let hint = match (&arg.kind, choice.knows(&sig.gives)) {
            (ExprKind::List(_), true) => Some(Type::List(Box::new(sig.gives.clone()))),
            (ExprKind::Generator(_), true) => Some(wanted.clone()),
            _ => None,
        };
        let value = self.value_as(arg, hint.as_ref());

        let ty = match &value.ty {
            Type::Iterator(one) => &one.gives,
            Type::List(item) => item.as_ref(),
            _ => return value,
        };

        if function == "__crn_std::itertools::_starting" && matches!(ty, Type::Maybe(_)) {
            let why = "an optional item may already be None, so omit the initial value";
            self.wrong_type(
                arg.span,
                why.to_owned(),
                "start with the first item",
                "accumulate(items, func)".into(),
            );
            return self.broken_at(arg.span);
        }

        if function == "__crn_std::itertools::zip_longest" && matches!(ty, Type::Maybe(_)) {
            let why = "this item is already optional, so a missing position would add another None";
            self.wrong_type(
                arg.span,
                why.to_owned(),
                "supply a fill value",
                "fillvalue=...".into(),
            );
            return self.broken_at(arg.span);
        }

        self.walk_list(arg, value)
    }

    /// One walk of a retained list, using the library's ordinary generator.
    fn walk_list(&mut self, arg: &tree::Expr, value: Expr) -> Expr {
        let Type::List(item) = &value.ty else { return value };

        if item.has_own_parts() || matches!(**item, Type::Own(_)) {
            let why = "an iterator cannot keep a borrowed list item".to_owned();
            self.wrong_type(
                arg.span,
                why,
                "give the fields you need",
                "(x.name for x in items)".into(),
            );
            return self.broken_at(arg.span);
        }

        let walk = "__crn_std::itertools::_walk";
        let Some(head) = self.heads.get(walk).cloned() else { return value };
        let mut picked = Choice::new(&head, None);
        picked.input = Some(Box::new(value));
        let args = [Arg { name: None, value: arg.clone() }];
        let (kind, ty) = self.call_of(walk, &head, picked, &args, arg);
        Expr { kind, ty, span: arg.span }
    }

    /// The constructor and update both count items, but retain the counts of a mapping.
    fn counter_input(
        &mut self,
        arg: &Arg,
        wanted: Option<&Type>,
    ) -> (&'static str, &'static str, Box<Expr>) {
        let mapping = |ty: &Type| matches!(ty, Type::Dict(..)) || ty.key() == Some(COUNTER);
        let input = match (&arg.value.kind, wanted) {
            (ExprKind::Dict(entries), Some(Type::List(key))) if entries.is_empty() => {
                let counts = Type::Dict(key.clone(), Box::new(Type::Int));
                self.value_as(&arg.value, Some(&counts))
            }
            _ => self.items_for(&arg.value, wanted, mapping),
        };

        let (make, update) = match &input.ty {
            Type::Dict(..) => ("__crn_std::collections::_from_counts", "_update_counts"),
            ty if ty.key() == Some(COUNTER) => {
                ("__crn_std::collections::_from_counter", "_update_counter")
            }
            _ => (COUNTER, "update"),
        };
        (make, update, Box::new(input))
    }

    /// Select the library constructor after checking the single argument once.
    pub(super) fn counter_constructor(
        &mut self,
        name: &str,
        head: &Head,
        args: &[Arg],
        choice: &mut Choice,
    ) -> Option<(&'static str, Head)> {
        let [arg] = args else { return None };
        if name != COUNTER {
            return None;
        }
        let list = head.params.first()?.ty.with(&choice.chosen);
        let (make, _, input) = self.counter_input(arg, choice.knows(&list).then_some(&list));
        choice.input = Some(input);
        if make == COUNTER {
            return None;
        }
        Some((make, self.heads.get(make)?.clone()))
    }

    /// Only mappings supply counts. A list of pairs still counts each pair as a key.
    pub fn counter_update(
        &mut self,
        receiver: &Type,
        method: &str,
        args: &[Arg],
    ) -> Option<(&'static str, Head, Option<Box<Expr>>)> {
        let [arg] = args else { return None };
        if receiver.key() != Some(COUNTER) || method != "update" {
            return None;
        }
        let normal = self.method_of(receiver, method)?;
        let (_, name, items) = self.counter_input(arg, normal.params.first().map(|p| &p.ty));
        Some((name, self.method_of(receiver, name)?, Some(items)))
    }
}
