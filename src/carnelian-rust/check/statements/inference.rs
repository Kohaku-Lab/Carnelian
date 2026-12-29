//! The first use that determines each type in an empty local collection.

use crate::check::checker::Checker;
use crate::diagnostics::{Kind, Repair};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// The collection's shape and where its keys and items got their types.
pub struct Empty {
    ty: Type,
    key: Option<Span>,
    item: Option<Span>,
}

/// Fills one missing type with the first concrete one.
fn learn(ty: &mut Type, first: &mut Option<Span>, given: &Type, span: Span) -> bool {
    if first.is_some() || given.has(&|t| matches!(t, Type::None | Type::Broken)) {
        return false;
    }
    *ty = given.clone();
    *first = Some(span);
    true
}

impl Empty {
    /// An annotation with examples in the slots still unknown.
    fn example(&self) -> String {
        match &self.ty {
            Type::Dict(key, item) => {
                let key = self.key.map_or(&Type::Str, |_| key.as_ref());
                let item = self.item.map_or(&Type::Int, |_| item.as_ref());
                format!("dict[{key}, {item}] = {{}}")
            }
            Type::List(_) => "list[int] = []".to_owned(),
            _ => "set[int] = set()".to_owned(),
        }
    }
}

impl Checker {
    /// Supplies the type of a local empty literal on each pass through the function.
    pub fn empty_local(&mut self, name: &tree::Name, value: &tree::Expr) -> Option<Type> {
        if name.text.contains('.') {
            return None;
        }

        let (ty, kind) = match &value.kind {
            tree::ExprKind::List(items) if items.is_empty() => {
                (Type::List(Box::new(Type::Broken)), "list")
            }
            tree::ExprKind::Dict(items) if items.is_empty() => {
                (Type::Dict(Box::new(Type::Broken), Box::new(Type::Broken)), "dict")
            }

            tree::ExprKind::Call { callee, args }
                if args.is_empty()
                    && callee.name().and_then(|n| self.builtin_named(n)) == Some(Function::Set) =>
            {
                (Type::Set(Box::new(Type::Broken)), "set")
            }
            _ => return None,
        };

        let entry =
            self.empty.entry(name.span.start).or_insert(Empty { ty, key: None, item: None });
        let ty = entry.ty.clone();
        if ty.has(&|part| *part == Type::Broken) {
            let message = format!("nothing says what this {kind} holds");
            let write = format!("{}: {}", name.text, entry.example());
            self.wrong_type(value.span, message, "say it with the name", write);
        }
        Some(ty)
    }

    /// The declaration site of a local from the current function.
    fn local_site(&self, value: &Expr) -> Option<usize> {
        let ExprKind::Local(var) = value.kind else { return None };
        if self.sealed.is_some_and(|first| var < first) {
            return None;
        }
        Some(self.vars[var].site)
    }

    /// Whether the collection's item type is still unknown.
    pub fn awaits_type(&self, value: &Expr) -> bool {
        self.local_site(value)
            .and_then(|site| self.empty.get(&site))
            .is_some_and(|entry| entry.item.is_none())
    }

    /// Records new information and asks to recheck the function with it from the start.
    pub fn infer_collection(&mut self, value: &Expr, candidate: &Type, span: Span) {
        let Some(site) = self.local_site(value) else { return };
        let Some(entry) = self.empty.get_mut(&site) else { return };
        match (&mut entry.ty, candidate) {
            (Type::List(item), Type::List(given)) | (Type::Set(item), Type::Set(given)) => {
                self.again |= learn(item, &mut entry.item, given, span);
            }
            (Type::Dict(key, item), Type::Dict(k, v)) => {
                self.again |= learn(key, &mut entry.key, k, span);
                self.again |= learn(item, &mut entry.item, v, span);
            }
            _ => {}
        }
    }

    /// A membership test supplies a list or set item, or just a dictionary key.
    pub fn infer_member(&mut self, of: &Expr, item: &Expr) {
        let Some(site) = self.local_site(of) else { return };
        let Some(entry) = self.empty.get_mut(&site) else { return };
        match &mut entry.ty {
            Type::Dict(key, _) => self.again |= learn(key, &mut entry.key, &item.ty, item.span),
            Type::List(ty) | Type::Set(ty) => {
                self.again |= learn(ty, &mut entry.item, &item.ty, item.span)
            }
            _ => {}
        }
    }

    /// A dictionary entry supplies both a key and a value.
    pub fn infer_entry(&mut self, of: &Expr, key: &Expr, item: &Type) {
        let Some(site) = self.local_site(of) else { return };
        let Some(entry) = self.empty.get_mut(&site) else { return };
        if let Type::Dict(k, v) = &mut entry.ty {
            self.again |= learn(k, &mut entry.key, &key.ty, key.span);
            self.again |= learn(v, &mut entry.item, item, key.span);
        }
    }

    /// Items, defaults and keys supplied by a collection method.
    pub fn infer_method(
        &mut self,
        of: &Expr,
        method: Method,
        args: &[Expr],
        gives: &mut Type,
        before: usize,
    ) {
        let Some(item) = args.last() else { return };
        self.collection_origin(of, before, item.span.start);
        if self.found.len() > before && matches!(method, Method::Append | Method::Insert) {
            self.optional_item(of, item, before);
        }

        match method {
            Method::Append | Method::Insert | Method::Add => {
                self.infer_member(of, item);
                if let ExprKind::Method { method: Method::SetDefault, of: dict, args } = &of.kind {
                    let ty = Type::List(Box::new(item.ty.clone()));
                    self.infer_entry(dict, &args[0], &ty);
                }
            }
            Method::Extend => self.infer_collection(of, &item.ty, item.span),

            Method::Get | Method::SetDefault => {
                if args.len() == 1 {
                    self.infer_member(of, item);
                } else if *gives == Type::Broken {
                    self.infer_entry(of, &args[0], &item.ty);
                    *gives = item.ty.clone();
                }
            }
            _ => {}
        }
    }

    /// A missing item alongside values needs an explicit optional item type.
    fn optional_item(&mut self, of: &Expr, item: &Expr, before: usize) {
        let (ExprKind::Local(var), Type::List(ty), ExprKind::Nothing) =
            (&of.kind, &of.ty, &item.kind)
        else {
            return;
        };
        if !self.empty.contains_key(&self.vars[*var].site) {
            return;
        }

        let name = &self.vars[*var].name;
        if let Some(error) = self.found[before..].iter_mut().find(|e| e.span == item.span) {
            error.repairs.push(Repair {
                means: "allow missing items".to_owned(),
                write: format!("{name}: list[{ty} | None] = []"),
                edit: None,
            });
        }
    }

    /// Adds the source of an inferred type to a conflicting use.
    pub fn collection_origin(&mut self, of: &Expr, before: usize, from: usize) {
        if before == self.found.len() {
            return;
        }
        let Some(site) = self.local_site(of) else { return };
        let Some(entry) = self.empty.get(&site) else { return };

        let Some(first) = entry.item.or(entry.key) else { return };
        let line = self.own_source.place(first.start).line;
        for error in &mut self.found[before..] {
            if error.kind == Kind::Type && error.span.start >= from && error.span.start > first.end
            {
                error.message += &format!(" ({} inferred on line {line})", entry.ty);
            }
        }
    }
}
