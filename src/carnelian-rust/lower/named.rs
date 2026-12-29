//! Values that have a name in the whole file, and enums.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Const, Enum, Expr, Field, Variant};
use crate::lower::names::{name, type_name};
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, is_public, ExprKind, Param};
use crate::types::{short, Type};

impl Lowerer<'_> {
    /// `const NAME: ty = value;`, or a `static` for what has to be made when it is needed first.
    pub fn constant(&mut self, one: &program::Const) -> Const {
        let ty = &one.value.ty;
        let is_made = !ty.is_plain() && !matches!(ty, Type::Str | Type::Bytes);

        let (ty, value) = match ty {
            Type::Str => ("&str".to_owned(), self.plain(&one.value)),
            Type::Bytes => ("&[u8]".to_owned(), self.plain(&one.value)),
            ty => (owned(ty), self.owned(&one.value)),
        };

        Const {
            public: is_public(&one.name),
            name: name(&one.name),
            ty,
            value,
            is_made,
            span: one.span,
        }
    }

    /// The value of a name of the whole file.
    pub fn named_value(&self, text: &str, ty: &Type) -> (Expr, Rep) {
        let made = Expr::Name(crate::lower::names::path(text, name));
        match ty {
            Type::Str | Type::Bytes => (made, Rep::Slice),
            ty if ty.is_plain() => (made, Rep::Plain),
            _ => (made.deref(), Rep::Place),
        }
    }

    /// An enum with its methods.
    pub fn enumeration(&mut self, one: &program::Enum) -> Enum {
        let variants = one.variants.iter().map(|variant| {
            let fields = variant.parts.iter().map(|part| Field {
                public: false,
                name: name(&part.name),
                ty: match part.ty == one.ty {
                    true => format!("Box<{}>", owned(&part.ty)),
                    false => owned(&part.ty),
                },
                value: None,
                span: part.span.unwrap_or(variant.span),
            });

            Variant {
                name: type_name(&variant.name),
                written: variant.name.clone(),
                fields: fields.collect(),
                span: variant.span,
            }
        });

        let variants = variants.collect();
        let mut methods = self.methods(&one.methods, &one.name);
        let mut abilities =
            self.abilities(&one.name, &[], &mut methods, &one.kept, one.says, one.span);
        abilities.is_plain = one.ty.is_plain();
        let methods = methods.into_iter().map(|(_, method)| method).collect();

        // What Rust can do with every value of it.
        let is_equal = one.is_equal && !one.says.equal;
        let mut asked = Vec::new();
        if one.ty.is_plain() {
            asked.push("Copy".to_owned());
        }
        if one.ty.is_key() && is_equal {
            asked.extend(["Eq", "Hash"].map(str::to_owned));
        }
        asked.extend(one.derives.clone());

        Enum {
            public: is_public(&one.name),
            name: type_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            can: self.derivable(&one.name, is_equal, &asked),
            abilities,
            variants,
            is_shown: false,
            methods,
            span: one.span,
        }
    }

    /// `Shape::Circle { radius: value }`.
    pub fn variant(&mut self, of: &str, which: &str, args: &[program::Expr]) -> Expr {
        let parts = self.variants.get(&(of.to_owned(), which.to_owned())).cloned();
        let fields = parts.unwrap_or_default().into_iter().zip(args).map(|(part, arg)| {
            let value = self.owned(arg);
            let is_inside = part.ty.key() == Some(of) && matches!(part.ty, Type::Enum(_));
            let value = if is_inside { Expr::call("Box::new", value) } else { value };
            (name(&part.name), value)
        });

        let fields = fields.collect();
        Expr::Record { name: format!("{}::{}", type_name(of), type_name(which)), fields }
    }
}

/// The parts of every variant, by the names of its enum and its own.
pub fn variants_of(program: &program::Program) -> Vec<((String, String), Vec<Param>)> {
    let all = program.enums.iter().chain(&program.other_enums).flat_map(|one| {
        let variants = one.variants.iter();
        variants.map(|variant| ((one.name.clone(), variant.name.clone()), variant.parts.clone()))
    });
    all.collect()
}

/// Whether a value is written out, so that Rust does not know the size of its numbers.
pub fn needs_size(value: &program::Expr) -> bool {
    match &value.kind {
        ExprKind::Narrowed(inner) => matches!(inner.kind, ExprKind::Int(_) | ExprKind::Float(_)),
        ExprKind::List(all) | ExprKind::Set(all) | ExprKind::Tuple(all) => {
            all.iter().any(needs_size)
        }
        ExprKind::Some(inner) => needs_size(inner),
        ExprKind::Dict(all) => all.iter().any(|(key, one)| needs_size(key) || needs_size(one)),
        _ => false,
    }
}
