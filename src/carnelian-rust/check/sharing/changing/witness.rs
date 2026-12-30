//! Who else would see a change, and what is said about that.

use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, Mode, Role, VarId};
use crate::source::Span;
use crate::types::Type;

/// Who else would see a change.
pub enum Witness {
    Caller,
    Var(VarId),
    /// Everybody, because it is a value of the whole file, which has this name.
    File(String),
    /// The same variable, or what it is an item of, which has it in two places.
    Itself(VarId),
}

impl Checker {
    /// Somebody who may look at one of these objects later. They change where `var` has them.
    pub fn witness(&self, var: VarId, changed: &Nodes) -> Option<Witness> {
        let heap = &self.state.heap;
        if let Some(name) = self.of_whole_file(changed) {
            return Some(Witness::File(name));
        }
        if !heap.caller.is_disjoint(changed) {
            return Some(Witness::Caller);
        }

        // An item that changes is changed in what it comes from.
        let above = self.above(var);
        let looks = |other: &VarId| {
            !above.contains(other)
                && self.looks_later(*other)
                && !heap.reach(&heap.vars[*other]).is_disjoint(changed)
        };
        if let Some(other) = (0..self.vars.len()).find(looks) {
            return Some(Witness::Var(other));
        }

        above.into_iter().find_map(|owner| {
            let source = self.source_of(owner).map(|at| &heap.sources[at]);
            let mut trees = [Some(&heap.vars[owner]), source].into_iter().flatten();
            trees.any(|roots| heap.is_doubled(roots, changed)).then_some(Witness::Itself(owner))
        })
    }

    /// Says who would see the change.
    pub fn not_alone(
        &mut self,
        witness: &Witness,
        root: VarId,
        place: &Expr,
        written: &str,
        span: Span,
    ) {
        if let Some(name) = self.outlives_its_with(witness, root) {
            return self.is_behind_its_with(&name, span);
        }

        let top = self.above(root).last().copied().unwrap_or(root);
        let mut wrong = Diagnostic::new(Kind::Type, span, self.who_sees(witness, root, top));

        // A parameter can say that it is changed or taken. Everything else can be copied.
        if let Witness::Caller = witness {
            if let Some((means, word, at, insert)) = self.caller_repair(root, top) {
                wrong = wrong.or(means, word);
                if !insert.is_empty() {
                    wrong = wrong.edit(Span::new(at, at), insert);
                }
            }
        }

        if let Some(owner) = self.item_owner(witness, root) {
            let name = &self.vars[root].name;
            self.item_changes.insert(span.start, (name.clone(), self.vars[owner].name.clone()));
            if self.never_copied(&self.vars[root].ty).is_none() {
                wrong =
                    wrong.or("change a separate copy instead", format!("{name} = clone({name})"));
            }
            self.found.push(wrong);
            return;
        }

        let is_flat = matches!(&place.ty, Type::List(item) if !item.can_change());
        let write = match is_flat {
            true => format!("own = [one for one in {written}]"),
            false => format!("own = clone({written})"),
        };

        self.found.push(self.add_sharing_repairs(wrong, witness, place, write));
    }

    /// A container with the object in one of its entries, not another name for it.
    fn item_owner(&self, witness: &Witness, root: VarId) -> Option<VarId> {
        let heap = &self.state.heap;
        let owner = match *witness {
            Witness::Var(other) => other,
            Witness::Caller => {
                heap.vars[root].iter().filter_map(Node::param).find(|id| *id != root)?
            }
            _ => return None,
        };

        let holds = match &self.vars[owner].ty {
            Type::List(item) | Type::Dict(_, item) => **item == self.vars[root].ty,
            Type::Tuple(parts) => parts.contains(&self.vars[root].ty),
            _ => false,
        };
        (holds && !heap.reach(&heap.vars[owner]).is_disjoint(&heap.vars[root])).then_some(owner)
    }

    /// Appends clone or recursive-walk repairs for a sharing violation.
    fn add_sharing_repairs(
        &self,
        mut wrong: Diagnostic,
        witness: &Witness,
        place: &Expr,
        write: String,
    ) -> Diagnostic {
        if let Witness::Var(other) = witness {
            let info = &self.vars[*other];
            if info.name != "self" && !matches!(info.role, Role::Me(_)) {
                let name = &info.name;
                let means = format!("give `{name}` a value of its own before");
                wrong = wrong.or(&means, format!("{name} = clone({name})"));
            }

            if self.has_boxed_field(&place.ty) {
                wrong = wrong
                    .or("walk recursively on the class", "if self.next is not None: self.next....");
            }
        }

        if self.never_copied(&place.ty).is_none() {
            wrong = wrong.or("change one of your own", write);
        }
        wrong
    }

    /// A call needs mutable access even when its body makes no visible change.
    pub(super) fn read_only_argument(
        &mut self,
        top: VarId,
        place: &Expr,
        written: &str,
        span: Span,
    ) {
        let name = &self.vars[top].name;
        let message = format!("`{name}` is read-only, and this call needs mutable access");
        let mut wrong = Diagnostic::new(Kind::Type, span, message);
        if let Some((means, word, at, insert)) = self.caller_repair(top, top) {
            wrong = wrong.or(means, word).edit(Span::new(at, at), insert);
        }

        if self.never_copied(&place.ty).is_none() {
            wrong = wrong.or("or pass `own` instead", format!("own = clone({written})"));
        }
        self.found.push(wrong);
    }

    /// Suggests `mutable` or `own` on the signature when mutating a caller-owned value.
    fn caller_repair(
        &self,
        root: VarId,
        top: VarId,
    ) -> Option<(&'static str, String, usize, &'static str)> {
        let variable = &self.vars[top];
        match variable.role {
            Role::Me(Mode::Read) => {
                return Some((
                    "say so in the first line",
                    "mutable self".into(),
                    variable.site,
                    "mutable ",
                ));
            }

            Role::Param(_) if matches!(variable.ty, Type::Maybe(_)) => {
                let word = format!("{}: own {}", variable.name, variable.ty);
                return Some(("ask the caller for the thing itself", word, variable.site, ""));
            }
            Role::Param(_) => {
                let word = format!("mutable {}: {}", variable.name, variable.ty);
                return Some(("say so in the first line", word, variable.site, "mutable "));
            }
            _ => {}
        }

        let heap = &self.state.heap;
        let param = heap
            .reach(&heap.vars[root])
            .iter()
            .filter_map(Node::param)
            .find(|var| self.vars[*var].role == Role::Param(Mode::Read))?;

        let info = &self.vars[param];
        match info.ty {
            Type::Maybe(_) => {
                let word = format!("{}: own {}", info.name, info.ty);
                Some(("ask the caller for the thing itself", word, info.site, ""))
            }
            Type::List(_) | Type::Dict(..) => {
                let word = format!("mutable {}: {}", info.name, info.ty);
                Some(("say so in the first line", word, info.site, "mutable "))
            }
            _ => None,
        }
    }

    /// Whether `ty` is a class with at least one recursive boxed field (`Option<Box<T>>`).
    fn has_boxed_field(&self, ty: &Type) -> bool {
        ty.bare()
            .key()
            .and_then(|name| self.heads.get(name))
            .is_some_and(|head| head.params.iter().any(|field| field.boxed))
    }

    /// Says once in a function that a name is used behind its `with`.
    fn is_behind_its_with(&mut self, name: &str, span: Span) {
        let message = format!("`{name}` is used behind its `with`, where it would be another one");
        let is_here = |at: usize| {
            let first = self.entered.iter().map(|one| one.at).min();
            let last = self.entered.iter().map(|one| one.end).max();
            first.is_some_and(|first| first <= at) && last.is_some_and(|last| at <= last)
        };

        let is_said = |one: &Diagnostic| is_here(one.span.start) && one.message == message;
        if !self.found.iter().any(is_said) {
            let means = "keep what you need of it there";
            self.wrong_type(span, message, means, format!("kept = {name}...."));
        }
    }

    /// The name for what a `with` holds, when it got a variable of its own because the program says it again
    /// behind the block around the `with`.
    fn outlives_its_with(&self, witness: &Witness, root: VarId) -> Option<String> {
        let Witness::Var(other) = witness else {
            return None;
        };
        let names = [&self.vars[root].name, &self.vars[*other].name];
        let is_held = |name: &&&String| name.starts_with("with.");
        names.iter().find(is_held)?;
        names.iter().find(|name| !is_held(name)).map(|name| name.to_string())
    }

    /// Who would see a change of `root`, which is a part of `top`, in words.
    fn who_sees(&self, witness: &Witness, root: VarId, top: VarId) -> String {
        let heap = &self.state.heap;
        match witness {
            Witness::Caller => {
                let is_whole = !heap.caller.is_disjoint(&heap.vars[top]);
                let how = if is_whole { "belongs" } else { "holds something that belongs" };
                let name = &self.vars[top].name;
                format!("`{name}` {how} to the caller, who would see the change")
            }

            Witness::File(name) => {
                format!("this is also `{name}`, a value of the whole file, which never changes")
            }
            Witness::Var(other) => {
                let name = &self.vars[root].name;
                format!("`{name}` {}, and both would change", self.common(root, *other))
            }
            Witness::Itself(owner) => {
                let name = &self.vars[*owner].name;
                format!("`{name}` holds the same value twice, and both would change")
            }
        }
    }

    /// The words for what two variables have in common, behind the name of the first.
    fn common(&self, var: VarId, other: VarId) -> String {
        let (heap, name) = (&self.state.heap, &self.vars[other].name);
        let (mine, others) = (&heap.vars[var], &heap.vars[other]);
        let below = heap.reach(others);

        if !mine.is_disjoint(others) {
            format!("is also `{name}`")
        } else if !mine.is_disjoint(&below) {
            format!("is also in `{name}`")
        } else if !heap.reach(mine).is_disjoint(others) {
            format!("holds something that is also `{name}`")
        } else {
            format!("holds something that is also in `{name}`")
        }
    }
}
