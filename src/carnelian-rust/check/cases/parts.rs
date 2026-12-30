//! What a `case` says, and the names it gives to parts of the value.

use std::collections::BTreeMap;

use crate::check::cases::lists::written;
use crate::check::checker::Checker;
use crate::check::sharing::{Nodes, Site};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Case, Expr, ExprKind, VarId};
use crate::syntax::tree::{self, CaseKind};
use crate::types::Type;

/// What is known while a case is read.
pub struct Found {
    /// The value that is compared, if it has a name.
    pub from: Option<Expr>,
    /// The objects that the part at hand may be.
    pub nodes: Nodes,
    /// The objects that have a name already.
    pub named: Nodes,
    /// The names that the case has given so far.
    names: BTreeMap<String, VarId>,
    /// The names that another side of a `|` gave, which this one has to give too.
    other: Option<BTreeMap<String, VarId>>,
    /// Whether the part at hand is no part of another one, but the value itself.
    pub is_whole: bool,
    /// Whether a case before took `None`.
    pub is_past_none: bool,
    /// Whether the part at hand is inside of another value, where Rust cannot look into a list.
    pub is_inside: bool,
    /// The values that stand side by side, if it is several, and whether the case at hand is for all of
    /// them.
    pub columns: Vec<Expr>,
    pub is_for_all: bool,
}

impl Found {
    /// Before a case for `subject`, which may be these objects.
    pub fn new(subject: &Expr, nodes: Nodes) -> Self {
        Found {
            from: subject.root().is_some().then(|| subject.clone()),
            nodes,
            named: Nodes::new(),
            names: BTreeMap::new(),
            other: None,
            is_whole: true,

            is_past_none: false,
            is_inside: false,
            columns: match &subject.kind {
                ExprKind::Tuple(parts) => parts.clone(),
                _ => Vec::new(),
            },
            is_for_all: false,
        }
    }
}

impl Checker {
    /// A case for a value of type `ty`.
    pub fn case(&mut self, case: &tree::Case, ty: &Type, found: &mut Found) -> Case {
        let is_whole = std::mem::replace(&mut found.is_whole, false);
        found.is_for_all = is_whole && !found.columns.is_empty();
        self.can_look(case, ty, found);

        match (&case.kind, ty) {
            (CaseKind::Any, _) => Case::Any,
            (CaseKind::Name(name), ty)
                if is_whole && !(found.is_past_none && matches!(ty, Type::Maybe(_))) =>
            {
                self.whole(name, ty, found, Case::Any)
            }
            (CaseKind::As(inner, name), _) if is_whole => {
                found.is_whole = true;
                let inner = self.case(inner, ty, found);
                self.whole(name, ty, found, inner)
            }

            (CaseKind::As(inner, name), _) => {
                let nodes = found.nodes.clone();
                let inner = self.case(inner, ty, found);
                found.nodes = nodes;
                Case::As(Box::new(inner), self.found_name(name, ty, found))
            }
            (CaseKind::Either(all), _) => self.either(all, ty, found, is_whole),

            // What is not `None` is looked at without that.
            (CaseKind::Value(value), Type::Maybe(_)) if is_none(value) => Case::Nothing,
            (CaseKind::Name(name), Type::Maybe(inner)) if is_whole && found.is_past_none => {
                Case::Some(Box::new(Case::Name(self.found_name(name, inner, found))))
            }
            (CaseKind::Name(name), _) => Case::Name(self.found_name(name, ty, found)),
            (_, Type::Maybe(inner)) => Case::Some(Box::new(self.case(case, inner, found))),

            _ => self.case_inside(case, ty, found),
        }
    }

    /// Says what a case of this kind cannot do.
    fn can_look(&mut self, case: &tree::Case, ty: &Type, found: &Found) {
        if let CaseKind::Name(name) = &case.kind {
            self.is_no_variant(name, ty);
        }

        if let (CaseKind::List(_), true) = (&case.kind, found.is_inside) {
            let what = "a case for a list inside of another value";
            self.not_yet(case.span, what, "match row:".to_owned());
        }
    }

    /// A case that says what is in the value, or what the value is.
    fn case_inside(&mut self, case: &tree::Case, ty: &Type, found: &mut Found) -> Case {
        if let Some(wrapped) = self.wrapped_case(case, ty, found) {
            return wrapped;
        }

        match (&case.kind, ty) {
            (CaseKind::Value(value), _) => self.written_case(value, ty),
            (CaseKind::List(all), Type::List(item)) => self.list_case(all, item, found),
            (CaseKind::Tuple(all), Type::Tuple(parts)) => self.tuple_case(case, all, parts, found),
            (CaseKind::Made { path, parts }, Type::Enum(of)) => {
                self.variant_case(case, path, parts.as_deref(), of, found)
            }

            (CaseKind::Made { path, parts }, Type::Rust(of))
                if self.variants.contains_key(&of.path) =>
            {
                self.variant_case(case, path, parts.as_deref(), &of.enum_name(), found)
            }

            (_, Type::Broken) => self.nameless(case, found),
            (CaseKind::Made { .. }, Type::Class(..)) => {
                let message = "a case cannot look into an object so far".to_owned();
                let write = "case one if one.name == ...:".to_owned();
                self.wrong_type(case.span, message, "ask behind the case", write);
                self.nameless(case, found)
            }

            (CaseKind::List(_), _) => self.other_case(case, "a list", ty, found),
            (CaseKind::Tuple(_), _) => self.other_case(case, "several values", ty, found),

            (CaseKind::Made { path, .. }, _) => {
                let path: Vec<&str> = path.iter().map(|name| name.text.as_str()).collect();
                if let [owner, name] = path.as_slice() {
                    let of = self.taken_type(owner).and_then(|path| self.type_at(path));
                    if of.is_some_and(|one| one.constants.contains_key(*name)) {
                        let message = "a Rust constant cannot be used as a case".to_owned();
                        let write = format!("case value if value == {owner}.{name}:");
                        self.wrong_type(case.span, message, "compare it instead", write);
                        return self.nameless(case, found);
                    }
                }

                self.other_case(case, &format!("`{}`", path.join(".")), ty, found)
            }
            (CaseKind::Rest(_), _) => {
                self.wrong(Kind::Syntax, case.span, "`*` stands in a list of cases");
                self.nameless(case, found)
            }
            _ => self.nameless(case, found),
        }
    }

    /// A name for the whole value, which then means the same thing.
    fn whole(&mut self, name: &tree::Name, ty: &Type, found: &mut Found, case: Case) -> Case {
        let subject = found.from.clone().filter(Expr::is_steady);
        let is_apart = self.apart.contains(&name.span.start);
        if found.other.is_some() && ty.can_change() {
            let message = "a name for all of it stands behind the whole case".to_owned();
            self.wrong_type(name.span, message, "write it there", "case a | b as name:".to_owned());
        }

        match subject.filter(|_| !is_apart && found.other.is_none()) {
            Some(subject) => {
                if found.names.contains_key(&name.text) {
                    let message = format!("there are two names `{}`", name.text);
                    self.wrong(Kind::Name, name.span, message);
                }
                let has_value = matches!(case, Case::Some(_));
                found.names.insert(name.text.clone(), subject.root().unwrap_or_default());
                self.alias(name, subject);
                self.gets(&name.text, has_value);
                case
            }

            None => match (self.found_name(name, ty, found), case) {
                (var, Case::Any) => Case::Name(var),
                (var, case) => Case::As(Box::new(case), var),
            },
        }
    }

    /// A value that is written out.
    fn written_case(&mut self, value: &tree::Expr, ty: &Type) -> Case {
        let made = self.expected(value, ty, |given| {
            format!("this case is for {given}, and the value is {ty}")
        });
        match written(&made) {
            Some(case) => case,
            None => Case::Any,
        }
    }

    /// One of several cases, which all give the same names.
    fn either(&mut self, all: &[tree::Case], ty: &Type, found: &mut Found, is_whole: bool) -> Case {
        let (before, nodes, other) = (found.names.clone(), found.nodes.clone(), found.other.take());
        let mut first: Option<BTreeMap<String, VarId>> = other;
        let is_many = all.len() > 1;
        let mut made = Vec::new();

        for one in all {
            found.names = before.clone();
            found.nodes = nodes.clone();
            found.is_whole = is_whole;
            found.other = first.clone().or_else(|| is_many.then(BTreeMap::new));
            made.push(self.case(one, ty, found));

            // Whichever it is, the lines below find the same names.
            let mine: Vec<&String> = found.names.keys().collect();
            let same = first.as_ref().is_none_or(|first| first.keys().collect::<Vec<_>>() == mine);
            if !same {
                let message = "each side of `|` gives the same names, and these differ";
                let wrong = Diagnostic::new(Kind::Name, one.span, message);
                self.found.push(wrong.or("write a case for each", "case ...:"));
            }
            first.get_or_insert_with(|| found.names.clone());
        }

        // A text inside of a list is asked for behind the pattern, for all sides at once.
        let is_apart = is_whole && !found.columns.is_empty();
        let is_mixed = made.iter().any(|one| match one {
            Case::Tuple(parts) if is_apart => parts.iter().any(|part| part.has_text_inside(true)),
            one => one.has_text_inside(is_whole),
        });

        if is_mixed && Case::slices(&made).is_none() {
            let span = all[0].span.to(all[all.len() - 1].span);
            let message = "`|` stands between texts, and not around them, in a list so far";
            let wrong = Diagnostic::new(Kind::Type, span, message);
            self.found.push(wrong.or("write a case for each", "case ...:"));
        }
        found.other = None;
        Case::Either(made)
    }

    /// The variable for the part at hand, which gets a name.
    pub fn found_name(&mut self, name: &tree::Name, ty: &Type, found: &mut Found) -> VarId {
        let nodes = match ty.can_change() {
            true => self.state.heap.focus(&found.nodes, Site::new(name.span, Site::FOCUS)),
            false => Nodes::new(),
        };

        found.named.extend(nodes.iter().cloned());
        found.nodes = nodes;
        self.name_for(name, ty, found.from.clone(), found)
    }

    /// The variable that a name gets, or the one that it got on another side of a `|`.
    pub fn name_for(
        &mut self,
        name: &tree::Name,
        ty: &Type,
        from: Option<Expr>,
        found: &mut Found,
    ) -> VarId {
        if found.names.contains_key(&name.text) {
            let message = format!("there are two names `{}`", name.text);
            self.wrong(Kind::Name, name.span, message);
        }

        let known = found.other.as_ref().and_then(|other| other.get(&name.text)).copied();
        let var = match known {
            Some(var) => {
                if self.vars[var].ty != *ty {
                    let (first, message) = (&self.vars[var].ty, format!("`{}` is", name.text));
                    let message = format!("{message} {first} on the other side, and {ty} here");
                    self.wrong(Kind::Type, name.span, message);
                }
                self.state.heap.vars[var].extend(found.nodes.iter().cloned());
                var
            }

            None => self.item_var(name, ty.clone(), from, found.nodes.clone()),
        };

        found.names.insert(name.text.clone(), var);
        var
    }
}

/// Whether a value is `None`.
fn is_none(value: &tree::Expr) -> bool {
    matches!(value.kind, tree::ExprKind::None)
}
