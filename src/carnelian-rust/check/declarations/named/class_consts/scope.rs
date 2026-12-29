//! Scoping and inheritance for constants inside class and enum bodies.

use crate::check::checker::Checker;
use crate::program::is_public;
use crate::source::Span;
use crate::syntax::tree::{self, Class, Const, Expr, ExprKind, Item, Name};
use crate::types::{short, Size};

impl Checker {
    /// Resolves own class/enum constant names in constant values, field defaults, and method
    /// parameter defaults before blueprints and inheritance run.
    pub fn resolve_class_const_scopes(&mut self, items: &mut [Item]) {
        for item in items {
            if let Item::Class(one) = item {
                self.resolve_owner_consts(
                    &one.name.text,
                    &mut one.consts,
                    &mut one.fields,
                    &mut one.methods,
                );
            }

            if let Item::Enum(one) = item {
                self.resolve_owner_consts(
                    &one.name.text,
                    &mut one.consts,
                    &mut [],
                    &mut one.methods,
                );
            }
        }
    }

    /// Resolves inherited parent constant names inside subclass bodies after `kinds` flattens them.
    pub fn resolve_inherited_const_scopes(&mut self, items: &mut [Item]) {
        for item in items {
            let Item::Class(one) = item else {
                continue;
            };
            let own = self.own_class_consts.get(&one.name.text).cloned().unwrap_or_default();

            let inherited: Vec<String> = one
                .consts
                .iter()
                .filter(|c| !own.iter().any(|(name, _)| name == &c.name.text))
                .map(|c| c.name.text.clone())
                .collect();
            if inherited.is_empty() {
                continue;
            }

            let owner = one.name.text.clone();
            let has_own =
                |word: &str, at: usize| own.iter().any(|(name, pos)| name == word && *pos >= at);

            for c in &mut one.consts {
                let at = c.name.span.start;
                rewrite_scope(&owner, &mut c.value, &|w| {
                    inherited.iter().any(|name| name == w) && !has_own(w, at)
                });
            }

            for field in &mut one.fields {
                if let Some(default) = &mut field.default {
                    let at = field.name.span.start;
                    rewrite_scope(&owner, default, &|w| {
                        inherited.iter().any(|name| name == w) && !has_own(w, at)
                    });
                }
            }

            for method in &mut one.methods {
                let at = method.name.span.start;
                for param in &mut method.params {
                    if let Some(default) = &mut param.default {
                        rewrite_scope(&owner, default, &|w| {
                            inherited.iter().any(|name| name == w) && !has_own(w, at)
                        });
                    }
                }
            }
        }
    }

    /// Resolves class-body constant references for one class or enum.
    fn resolve_owner_consts(
        &mut self,
        owner: &str,
        consts: &mut [tree::Const],
        fields: &mut [tree::Param],
        methods: &mut [tree::Function],
    ) {
        let own: Vec<(String, usize)> =
            consts.iter().map(|one| (one.name.text.clone(), one.name.span.start)).collect();
        self.own_class_consts.insert(owner.to_owned(), own.clone());

        for one in consts {
            let at = one.name.span.start;
            rewrite_scope(owner, &mut one.value, &|w| {
                own.iter().any(|(c, pos)| c == w && *pos < at)
            });
        }

        for field in fields {
            if let Some(default) = &mut field.default {
                let at = field.name.span.start;
                rewrite_scope(owner, default, &|w| own.iter().any(|(c, pos)| c == w && *pos < at));
            }
        }

        for method in methods {
            let at = method.name.span.start;
            for param in &mut method.params {
                if let Some(default) = &mut param.default {
                    rewrite_scope(owner, default, &|w| {
                        own.iter().any(|(c, pos)| c == w && *pos < at)
                    });
                }
            }
        }
    }

    /// Gives a targeted error when a class-body expression names a constant defined below it.
    pub fn refused_class_const_ref(&mut self, owner: &str, expr: &Expr, at: usize) -> bool {
        let Some((word, span)) = self.find_missing_const_name(expr) else {
            return false;
        };

        let is_later = self
            .own_class_consts
            .get(owner)
            .is_some_and(|own| own.iter().any(|(name, pos)| name == &word && *pos >= at));
        if is_later {
            let message = format!("`{word}` is defined below this line in `{}`", short(owner));
            let write = format!("{word} = ...");
            self.wrong_type(span, message, "move it above this line", write);
            return true;
        }
        false
    }

    /// Finds the first bare `Name` in `expr` that is not a file-level constant or constructor call.
    fn find_missing_const_name(&self, expr: &Expr) -> Option<(String, Span)> {
        match &expr.kind {
            ExprKind::Name(word) if !self.is_const(word) => Some((word.clone(), expr.span)),
            ExprKind::Attribute { .. } => None,

            ExprKind::Call { callee, args } => {
                let is_ok = matches!(&callee.kind, ExprKind::Name(w) if w == "set" || Size::named(w).is_some())
                    || matches!(&callee.kind, ExprKind::Attribute { .. });
                if !is_ok {
                    return self.find_missing_const_name(callee);
                }
                args.iter().find_map(|arg| self.find_missing_const_name(&arg.value))
            }

            _ => expr.children().into_iter().find_map(|one| self.find_missing_const_name(one)),
        }
    }

    /// Suggests `self.NAME` when a method body reads a constant of its own class without `self.`.
    pub fn refused_method_const_name(&mut self, name: &str, span: Span) -> bool {
        let Some(class) = self.at.0.clone() else {
            return false;
        };
        if !self.class_consts.contains_key(&(class.clone(), name.to_owned())) {
            return false;
        }

        let message = format!("`{name}` is a constant of `{}`", short(&class));
        self.wrong_type(span, message, "read it from the object", format!("self.{name}"));
        true
    }
}

/// Copies non-overridden ancestor constants onto `class` as references to the defining ancestor.
pub fn inherit_consts(class: &mut Class, line: &[&Class]) {
    let own = std::mem::take(&mut class.consts);
    let mut consts = Vec::new();

    for (at, one) in line.iter().enumerate() {
        let is_foreign = one.name.text.contains("::");
        let target = if is_foreign && !is_public(short(&one.name.text)) {
            line[..at]
                .iter()
                .rev()
                .find(|above| is_public(short(&above.name.text)))
                .map_or(&one.name.text, |above| &above.name.text)
        } else {
            &one.name.text
        };

        for item in &one.consts {
            let skipped = is_foreign && item.name.text.starts_with('_');
            let taken = own.iter().chain(&consts).any(|c| c.name.text == item.name.text);
            if !skipped && !taken {
                let of = Expr { kind: ExprKind::Name(target.clone()), span: item.name.span };
                let value = Expr {
                    kind: ExprKind::Attribute { of: Box::new(of), name: item.name.clone() },
                    span: item.name.span,
                };

                consts.push(Const { name: item.name.clone(), others: Vec::new(), ty: None, value });
            }
        }
    }

    consts.extend(own);
    class.consts = consts;
}

/// Rewrites bare names matching `matches_const` in `expr` to `owner.NAME`.
fn rewrite_scope(owner: &str, expr: &mut Expr, matches_const: &impl Fn(&str) -> bool) {
    match &mut expr.kind {
        ExprKind::Name(word) if matches_const(word) => {
            let of = Box::new(Expr { kind: ExprKind::Name(owner.to_owned()), span: expr.span });
            let name = Name { text: word.clone(), span: expr.span };
            expr.kind = ExprKind::Attribute { of, name };
        }

        ExprKind::Negate(inner) | ExprKind::Not(inner) | ExprKind::IsNone { of: inner, .. } => {
            rewrite_scope(owner, inner, matches_const);
        }
        ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
            rewrite_scope(owner, left, matches_const);
            rewrite_scope(owner, right, matches_const);
        }

        ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            items.iter_mut().for_each(|one| rewrite_scope(owner, one, matches_const));
        }
        ExprKind::Dict(entries) => entries.iter_mut().for_each(|(k, v)| {
            rewrite_scope(owner, k, matches_const);
            rewrite_scope(owner, v, matches_const);
        }),
        ExprKind::Expanded { parts, .. } => {
            parts.iter_mut().for_each(|(_, one)| rewrite_scope(owner, one, matches_const));
        }

        ExprKind::Call { callee, args } => {
            rewrite_scope(owner, callee, matches_const);
            args.iter_mut().for_each(|arg| rewrite_scope(owner, &mut arg.value, matches_const));
        }

        ExprKind::Attribute { of, .. } => rewrite_scope(owner, of, matches_const),
        ExprKind::Index { of, at } => {
            rewrite_scope(owner, of, matches_const);
            rewrite_scope(owner, at, matches_const);
        }
        ExprKind::Choice { condition, yes, no } => {
            rewrite_scope(owner, condition, matches_const);
            rewrite_scope(owner, yes, matches_const);
            rewrite_scope(owner, no, matches_const);
        }
        _ => {}
    }
}
