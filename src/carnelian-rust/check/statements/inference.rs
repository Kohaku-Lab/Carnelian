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

/// Keeps one inner collection's shape until its item type is known.
fn learn(ty: &mut Type, first: &mut Option<Span>, given: &Type, span: Span) -> bool {
    if first.is_some() || given.has(&|t| *t == Type::None) {
        return false;
    }
    if given.has(&|t| *t == Type::Broken) {
        if *ty != Type::Broken || !matches!(given, Type::List(_) | Type::Set(_) | Type::Dict(..)) {
            return false;
        }
    } else {
        *first = Some(span);
    }

    *ty = given.clone();
    true
}

/// A concrete item for an incomplete annotation.
fn example_item(item: &Type) -> String {
    match item {
        Type::Set(_) => "set[int]".to_owned(),
        Type::List(_) => "list[int]".to_owned(),
        Type::Dict(..) => "dict[str, int]".to_owned(),
        Type::Broken => "int".to_owned(),
        other => other.to_string(),
    }
}

impl Empty {
    /// An annotation with examples in the slots still unknown.
    fn example(&self) -> String {
        match &self.ty {
            Type::Dict(key, item) => {
                let key = self.key.map_or(&Type::Str, |_| key.as_ref());
                format!("dict[{key}, {}] = {{}}", example_item(item))
            }
            Type::List(item) => format!("list[{}] = []", example_item(item)),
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
        let mut ty = entry.ty.clone();
        if entry.item.is_none() {
            if let Type::List(item) | Type::Dict(_, item) = &mut ty {
                **item = Type::Broken;
            }
        }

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

    /// The shape of an item being read, before its own item type is known.
    pub fn inner_shape(&self, value: &mut Expr) {
        if value.ty != Type::Broken {
            return;
        }
        let (ExprKind::Index { of, .. } | ExprKind::Entry { of, .. }) = &value.kind else { return };
        let Some(site) = self.local_site(of) else { return };
        let Some(entry) = self.empty.get(&site) else { return };
        if let Type::List(item) | Type::Dict(_, item) = &entry.ty {
            value.ty = (**item).clone();
        }
    }

    /// The collection containing a subscript or a `setdefault` result.
    fn infer_inner(&mut self, of: &Expr, given: Type, span: Span) {
        let outer = match &of.kind {
            ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Method { method: Method::SetDefault, of, .. } => of,
            _ => return,
        };
        let Some(site) = self.local_site(outer) else { return };
        let Some(entry) = self.empty.get_mut(&site) else { return };

        if let Type::List(item) | Type::Dict(_, item) = &mut entry.ty {
            self.again |= learn(item, &mut entry.item, &given, span);
        }
    }

    /// A dictionary entry supplies both a key and a value.
    pub fn infer_entry(&mut self, of: &Expr, key: &Expr, item: &Type) {
        let Some(site) = self.local_site(of) else {
            let ty = Type::Dict(Box::new(key.ty.clone()), Box::new(item.clone()));
            return self.infer_inner(of, ty, key.span);
        };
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
                if of.ty.has(&|t| *t == Type::Broken) {
                    let inner = Box::new(item.ty.clone());
                    let ty =
                        if method == Method::Add { Type::Set(inner) } else { Type::List(inner) };
                    self.infer_inner(of, ty, item.span);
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

        let Some(first) = entry.item else { return };
        if entry.ty.has(&|t| *t == Type::Broken) {
            return;
        }
        let line = self.own_source.place(first.start).line;

        for error in &mut self.found[before..] {
            if error.kind == Kind::Type
                && error.span.start >= from
                && self.own_source.place(error.span.start).line > line
            {
                error.message += &format!(" ({} inferred on line {line})", entry.ty);
            }
        }
    }
}
