//! Values reached while initializing a constant.

use std::collections::{HashMap, HashSet};

use crate::check::checker::Checker;
use crate::check::statements::every_value;
use crate::diagnostics::Kind;
use crate::program::{Const, Expr, ExprKind, Program};
use crate::source::Span;
use crate::syntax::tree::{self, Item};
use crate::types::Type;

impl Checker {
    /// Checks constants after their direct dependencies, even when written in the opposite order.
    pub fn initial_values(&mut self, module: &tree::Module) {
        let mut names = HashMap::new();
        let mut order = Vec::new();
        for item in &module.items {
            let (owner, constants) = match item {
                Item::Const(one) => (None, std::slice::from_ref(one)),
                Item::Class(one) => (Some(&one.name.text), one.consts.as_slice()),
                Item::Enum(one) => (Some(&one.name.text), one.consts.as_slice()),
                _ => continue,
            };

            for one in constants {
                let name = &one.name.text;
                let key = owner.map_or_else(|| name.clone(), |class| format!("{class}.{name}"));
                names.entry(key.clone()).or_insert(one);
                order.push(key);
            }
        }

        let mut chain = Vec::new();
        for key in &order {
            self.after_dependencies(key, module, &names, &mut chain);
        }
    }

    /// A path of names that have not yet received a type.
    fn after_dependencies<'a>(
        &mut self,
        key: &str,
        module: &tree::Module,
        names: &'a HashMap<String, &tree::Const>,
        chain: &mut Vec<&'a str>,
    ) {
        let Some((name, &one)) = names.get_key_value(key) else { return };
        let field =
            key.rsplit_once('.').map(|(owner, member)| (owner.to_owned(), member.to_owned()));
        let known = match &field {
            Some(key) => self.class_consts.contains_key(key),
            None => self.consts.contains_key(key),
        };
        if known {
            return;
        }

        if let Some(at) = chain.iter().position(|word| *word == key) {
            self.constant_cycle(one.name.span, &chain[at..], name);
            self.cyclic_value(field, &one.name);
            return;
        }

        chain.push(name);
        one.value.walk(&mut |expr| match &expr.kind {
            tree::ExprKind::Name(word) => self.after_dependencies(word, module, names, chain),
            tree::ExprKind::Attribute { of, name } => {
                if let tree::ExprKind::Name(owner) = &of.kind {
                    let key = format!("{owner}.{}", name.text);
                    self.after_dependencies(&key, module, names, chain);
                }
            }

            tree::ExprKind::Rescue { how: tree::Rescue::Pass | tree::Rescue::Other(_), .. } => {
                self.wrong(Kind::Type, expr.span, "a constant cannot raise; use `or stop`");
            }
            _ => {}
        });
        chain.pop();

        self.constructor_heads(&one.value, module);
        match field {
            Some(key) => self.associated_constant(key, one),
            None => self.constant(one),
        }
    }

    /// A cyclic initializer has no inferred type. Its users already have a diagnostic.
    fn cyclic_value(&mut self, field: Option<(String, String)>, name: &tree::Name) {
        let span = name.span;
        let value = self.broken_at(span);
        let broken = Const { name: name.text.clone(), span, value, vars: Vec::new() };
        if let Some(key) = field {
            self.class_consts.insert(key, broken);
        } else {
            self.consts.insert(name.text.clone(), broken);
        }
    }

    /// A lazy value must not initialize itself through a call.
    pub fn check_initializers(&mut self, program: &Program) {
        let mut graph = HashMap::new();
        let mut constants: Vec<_> =
            program.consts.iter().map(|one| (one.name.clone(), one)).collect();
        let owners = program
            .classes
            .iter()
            .map(|c| (&c.name.path, &c.consts))
            .chain(program.enums.iter().map(|e| (&e.name, &e.consts)));
        for (owner, items) in owners {
            constants.extend(items.iter().map(|one| (format!("{owner}.{}", one.name), one)));
        }

        for (name, one) in &constants {
            if one.value.is_static_value() || one.value.ty == Type::Broken {
                continue;
            }
            if !crate::program::by_steps() {
                self.shared_constant(one);
            }
            graph.insert(name.clone(), links([&one.value]));
        }
        if graph.is_empty() {
            return;
        }

        for (one, owner) in program.all_functions() {
            let name = match owner {
                Some(class) => format!("{class}.{}()", one.name),
                None => format!("{}()", one.name),
            };
            graph.insert(name, links(every_value(&one.body)));
        }

        let mut reported = HashSet::new();
        for (name, one) in &constants {
            let mut chain = Vec::new();
            if !reported.contains(name)
                && reaches(&graph, name, name, &mut chain, &mut HashSet::new())
            {
                self.constant_cycle(one.span, &chain, name);
                reported.extend(chain.iter().map(|name| name.to_string()));
            }
        }
    }

    /// The chain a constant follows back to itself.
    fn constant_cycle(&mut self, span: Span, path: &[&str], name: &str) {
        let through = path.join(" -> ");
        self.wrong(Kind::Type, span, format!("constant cycle: {through} -> {name}"));
    }

    /// A type inside a lazy constant that forbids sharing it across threads.
    fn shared_constant(&mut self, one: &Const) {
        let mut seen = HashSet::new();
        let mut types = vec![one.value.ty.clone()];
        while let Some(ty) = types.pop() {
            if !seen.insert(ty.clone()) {
                continue;
            }

            match ty.bare() {
                Type::Class(_, _)
                | Type::Enum(_)
                | Type::List(_)
                | Type::Tuple(_)
                | Type::Dict(_, _)
                | Type::Set(_) => {
                    types.extend(self.steps_of(&ty).into_iter().map(|(_, ty)| ty));
                }

                _ => {
                    for bound in ["Sync", "Send"] {
                        if !self.has_rust_trait(&ty, &format!("std::marker::{bound}")) {
                            let message = format!(
                                "`{}` is shared across threads, but {ty} is not `{bound}`",
                                one.name
                            );

                            self.wrong(Kind::Type, one.span, message);
                            return;
                        }
                    }
                }
            }
        }
    }
}

/// Names read and functions invoked by these expressions.
fn links<'a>(values: impl IntoIterator<Item = &'a Expr>) -> Vec<String> {
    let mut found = Vec::new();
    for value in values {
        value.walk(&mut |expr| match &expr.kind {
            ExprKind::Const(one) => found.push(one.name.clone()),
            ExprKind::ClassConst { of, name, .. } => found.push(format!("{of}.{name}")),
            ExprKind::Call { function, .. } => {
                let function = function
                    .strip_suffix("::new")
                    .map_or_else(|| function.clone(), |name| format!("{name}.__init__"));
                found.push(format!("{function}()"));
            }

            ExprKind::CallMethod { class, name, .. } => found.push(format!("{class}.{name}()")),
            ExprKind::CallStatic(call) => found.push(format!("{}.{}()", call.class, call.name)),
            _ => {}
        });
    }
    found
}

/// Whether `next` leads back to the constant at the start of this path.
fn reaches<'a>(
    graph: &'a HashMap<String, Vec<String>>,
    start: &str,
    next: &'a str,
    path: &mut Vec<&'a str>,
    seen: &mut HashSet<&'a str>,
) -> bool {
    let Some(edges) = graph.get(next) else { return false };
    if !seen.insert(next) {
        return false;
    }
    path.push(next);
    if edges.iter().any(|edge| edge == start || reaches(graph, start, edge, path, seen)) {
        return true;
    }
    path.pop();
    false
}
