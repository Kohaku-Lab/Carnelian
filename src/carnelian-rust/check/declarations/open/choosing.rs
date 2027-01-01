//! What the open types of a function stand for in one call.

use crate::check::checker::{Checker, Head};
use crate::check::crates::CLONE;
use crate::check::near::bare_builtin;
use crate::diagnostics::Kind;
use crate::program::{Ask, Default, Param};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{short, Chosen, Type, TypeParam};

/// The open types of a call, while its arguments are read.
#[derive(Clone, Default)]
pub struct Choice {
    pub names: Vec<String>,
    pub chosen: Chosen,
    /// Whether the program says them in brackets.
    pub is_written: bool,
    /// Rust bounds whose associated types are chosen by arguments.
    pub equations: Vec<crate::imports::Open>,
    /// A checked argument whose type determined this signature.
    pub input: Option<Box<crate::program::Expr>>,
}

impl Choice {
    /// Nothing is chosen so far, but what the wanted result tells.
    pub fn new(head: &Head, wanted: Option<&Type>) -> Self {
        let names: Vec<String> = head.generics.iter().map(|one| one.name.clone()).collect();
        let mut chosen = Chosen::new();
        if let (Some(wanted), false) = (wanted, names.is_empty()) {
            head.gives.learn(wanted, &names, &mut chosen);
        }
        Self { names, chosen, ..Self::default() }
    }

    /// Whether every open type in this one is known by now.
    pub fn knows(&self, ty: &Type) -> bool {
        let is_open = |name: &&String| !self.chosen.contains_key(*name);
        let open: Vec<String> = self.names.iter().filter(is_open).cloned().collect();
        !ty.is_open_in(&open)
    }
}

impl Checker {
    /// The same head with what was chosen in place of its open types. When one is not known, or cannot do
    /// what it has to, that is said.
    pub fn chosen_head(
        &mut self,
        key: &(Option<String>, String),
        head: &Head,
        choice: &mut Choice,
        span: Span,
    ) -> Head {
        self.infer_associated(choice, span);
        let name = &key.1;
        let imported = name.contains("::") || key.0.as_ref().is_some_and(|of| of.contains("::"));
        for one in &head.generics {
            let is_said = choice.chosen.values().any(|ty| *ty == Type::Broken);
            if one.name.starts_with('~') && is_said && !choice.chosen.contains_key(&one.name) {
                choice.chosen.insert(one.name.clone(), Type::Broken);
                continue;
            }

            let Some(ty) = choice.chosen.get(&one.name) else {
                let name = short(name);
                let own = one.name.trim_start_matches('~');
                let message = format!("nothing here says what `{own}` of `{name}` is");
                let is_open = |one: &&TypeParam| {
                    let own = std::slice::from_ref(&one.name);
                    let is_told = head.params.iter().any(|param| param.ty.is_open_in(own));
                    !one.name.starts_with('~') || !is_told
                };

                let brackets = vec!["int"; head.generics.iter().filter(is_open).count().max(1)];
                let brackets = brackets.join(", ");
                self.wrong_type(span, message, "say it", format!("{name}[{brackets}](...)"));
                choice.chosen.insert(one.name.clone(), Type::Broken);
                continue;
            };

            let ty = ty.clone();
            self.can_leave(&ty, span);
            self.can_all(name, head, imported, one, &ty, span);
            self.note_bounds(key, one, &ty);
            self.record_call(key, &ty, span);
            self.copy_bound(key, &one.name, &ty, span);
            self.is_never_absent(key, head, one, &ty, span);
        }

        // What a type of a crate can do depends on what it is made for.
        let head = with_types(head, &choice.chosen);
        let params = head.params.iter();
        let params = params.map(|one| Param { ty: self.renewed(&one.ty), ..one.clone() });
        let gives_own = head.gives_own.as_ref().map(|ty| Box::new(self.renewed(ty)));
        Head { params: params.collect(), gives: self.renewed(&head.gives), gives_own, ..head }
    }

    /// Notes what `clone` copies, directly or through a call, and the open types inside of it.
    pub fn copies_deeply(&mut self, ty: &Type, span: Span) {
        if ty.has(&|part| matches!(part, Type::Function(one) if !one.is_copied())) {
            let message = "a function that takes more than four values cannot be copied";
            self.wrong(Kind::Type, span, message);
        }
        if ty.has(&|part| part.is_container() && part.has(&Type::atomic_state)) {
            let message = "`clone` cannot make independent atomic values in a collection; `.copy()` would share the same counters";
            self.wrong(Kind::Type, span, message);
        }
        self.asks(ty, Ask::Copied, span);

        let copied = self.copied_types.entry(self.at.clone()).or_default();
        for name in self.open.keys() {
            if ty.has(&|part| matches!(part, Type::Param(one) if &one.name == name)) {
                copied.insert(name.clone());
            }
        }
    }

    /// What the caller must copy for this type parameter of the callee.
    fn copy_bound(&mut self, key: &(Option<String>, String), name: &str, ty: &Type, span: Span) {
        if self.copied_types.get(key).is_some_and(|all| all.contains(name)) {
            self.copies_deeply(ty, span);
        }
    }

    /// Class parameters chosen on the receiver rather than by the method arguments.
    pub fn copies_receiver(&mut self, key: &(Option<String>, String), args: &[Type], span: Span) {
        let Some(class) = &key.0 else { return };
        let Some(copied) = self.copied_types.get(key) else { return };
        let params = self.open_classes.get(class).into_iter().flatten();
        let actual: Vec<_> =
            params.zip(args).filter_map(|(p, ty)| copied.contains(&p.name).then_some(ty)).collect();
        for ty in actual {
            self.copies_deeply(ty, span);
        }
    }

    /// Checks that a type can do all that an open one has to.
    fn can_all(
        &mut self,
        name: &str,
        head: &Head,
        imported: bool,
        one: &TypeParam,
        ty: &Type,
        span: Span,
    ) {
        // A crate says itself when it copies something.
        let is_free = one.can.stays || one.name.starts_with('~');
        let missing = [
            (one.can.order && !self.has_order(ty), "Ordered"),
            (one.can.key && !ty.is_key(), "Key"),
            (one.can.text && !self.can_stand_for_shown(imported, ty), "Shown"),
            (one.can.equal && !self.has_equal(ty), "Equal"),
            (!is_free && !self.has_rust_trait(ty, CLONE), "copied"),
        ];

        let missing = missing.into_iter().find(|(is_missing, _)| *is_missing).map(|(_, one)| one);
        let of_program = one.traits.iter().find(|of| !self.has_trait(ty, of));
        let Some(missing) = missing.or(of_program.map(|of| short(of))) else {
            if one.can.text {
                self.note_shown(ty, span);
            }
            if one.can.equal {
                self.asks(ty, Ask::Compared, span);
            }
            return;
        };

        let missing = missing.to_owned();
        if *ty != Type::Broken {
            let name = short(name);
            let message = format!("`{name}` takes what is {missing}, and {ty} is not");

            if imported && missing == "Shown" && self.can_show(ty) {
                if let Some(text) = as_text(head, one) {
                    return self.wrong_type(
                        span,
                        message,
                        "give it text instead",
                        format!("{name}({text})"),
                    );
                }
            }
            self.wrong(Kind::Type, span, message);
        }
    }

    /// Whether the function's file can write this type and everything inside it.
    fn can_stand_for_shown(&self, imported: bool, ty: &Type) -> bool {
        if imported {
            let mut item = ty;
            while let Type::List(inner) | Type::Maybe(inner) = item {
                item = inner;
            }
            return matches!(item, Type::Int | Type::Float | Type::Bool | Type::Str);
        }

        // A generic `Shown` sees bytes and a list of u8 as the same Rust type.
        !ty.has(&|part| *part == Type::Bytes)
            && !matches!(ty.bare(), Type::Dict(..) | Type::Set(_) | Type::Tuple(_) | Type::Sized(_))
            && self.can_show(ty)
    }

    /// The types that a call writes in brackets behind the name.
    pub fn written_choice(&mut self, name: &str, head: &Head, at: &tree::Expr) -> Choice {
        let written: Vec<&tree::Expr> = match &at.kind {
            tree::ExprKind::Tuple(parts) => parts.iter().collect(),
            _ => vec![at],
        };

        let mut choice = Choice { is_written: true, ..Choice::new(head, None) };
        if written.len() != choice.names.len() {
            let count = choice.names.len();
            let message = match count {
                0 => format!("`{name}` leaves no type open"),
                1 => format!("`{name}` leaves one type open"),
                _ => format!("`{name}` leaves {count} types open"),
            };

            self.wrong(Kind::Type, at.span, message);
            let names = choice.names.iter();
            choice.chosen = names.map(|name| (name.clone(), Type::Broken)).collect();
            return choice;
        }

        for (name, one) in choice.names.clone().into_iter().zip(written) {
            let ty = as_type(one).map(|written| self.type_of(&written));
            if ty.is_none() {
                self.wrong(Kind::Type, one.span, "in these brackets stands a type");
            }
            choice.chosen.insert(name, ty.unwrap_or(Type::Broken));
        }
        choice
    }
}

/// The text conversion for a value or for each value of a list.
fn as_text(head: &Head, one: &TypeParam) -> Option<&'static str> {
    let is_one = |ty: &Type| matches!(ty, Type::Param(p) if p.name == one.name);
    let param = head.params.iter().find(|param| param.ty.has(&is_one))?;

    match &param.ty {
        ty if is_one(ty) => Some("str(value)"),
        Type::List(item) if is_one(item) => Some("[str(one) for one in rows]"),
        _ => None,
    }
}

/// The same head with these types in place of the open ones.
pub fn with_types(head: &Head, chosen: &Chosen) -> Head {
    if chosen.is_empty() {
        return head.clone();
    }

    let params = head.params.iter().map(|one| {
        let default = one.default.as_ref().map(|default| Default {
            value: default.value.rewritten(&str::to_owned, &|ty| ty.with(chosen)),
            ..default.clone()
        });
        Param { ty: one.ty.with(chosen), default, ..one.clone() }
    });
    let gives_own = head.gives_own.as_ref().map(|ty| Box::new(ty.with(chosen)));
    Head { params: params.collect(), gives: head.gives.with(chosen), gives_own, ..head.clone() }
}

/// A type that stands where a value could, such as `list[int]`.
fn as_type(value: &tree::Expr) -> Option<tree::TypeName> {
    let named = |name: &str, args: Vec<tree::TypeName>, or_none: bool| tree::TypeName {
        form: tree::TypeForm::Named,
        name: tree::Name { text: name.to_owned(), span: value.span },
        args,
        or_none,
        is_view: false,
        is_own: false,
    };

    match &value.kind {
        tree::ExprKind::Name(name) => Some(named(bare_builtin(name), Vec::new(), false)),
        tree::ExprKind::Index { of, at } => {
            let tree::ExprKind::Name(name) = &of.kind else {
                return None;
            };
            let args = match &at.kind {
                tree::ExprKind::Tuple(parts) => parts.iter().map(as_type).collect(),
                _ => as_type(at).map(|one| vec![one]),
            };
            Some(named(bare_builtin(name), args?, false))
        }

        tree::ExprKind::Binary { op: tree::Op::Either, left, right } => {
            let is_none = matches!(right.kind, tree::ExprKind::None);
            as_type(left).filter(|_| is_none).map(|ty| tree::TypeName { or_none: true, ..ty })
        }
        _ => None,
    }
}
