//! Values that have a name in the whole file, and enums.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Const, Enum, Expr, Field, Helper, Union, Variant};
use crate::lower::names::{const_name, name, type_name, variant_name};
use crate::lower::types::owned;
use crate::lower::values::calls::{has_bytes, wrap_bytes};
use crate::lower::values::Rep;
use crate::program::{self, is_public, ExprKind, Param};
use crate::types::{short, Type};

/// A reference to the one shared value held by a class or enum.
fn class_accessor(owner: &str, which: &str) -> Expr {
    let function = format!("{owner}::{}", name(&which.to_lowercase()));
    Expr::Call { function, args: Vec::new() }
}

impl Lowerer<'_> {
    /// `const NAME: ty = value;`, or a `static` for what has to be made when it is needed first.
    pub fn constant(&mut self, one: &program::Const) -> Const {
        let ty = &one.value.ty;
        let is_made = !one.value.is_static_value();

        if !one.vars.is_empty() {
            let kind = program::StmtKind::Return(Some(one.value.clone()));
            let init = program::Function {
                vars: one.vars.clone(),
                gives: ty.clone(),
                name: one.name.clone(),
                body: vec![program::Stmt { kind, span: one.span }],
                ..Default::default()
            };
            self.enters_function(&init, None);
        }

        let (ty, value) = match ty {
            Type::Str if !is_made => ("&str".to_owned(), self.plain(&one.value)),
            Type::Bytes if !is_made => ("&[u8]".to_owned(), self.plain(&one.value)),
            ty => (owned(ty), self.owned(&one.value)),
        };

        Const {
            public: is_public(&one.name),
            name: const_name(&one.name),
            ty,
            value,
            is_made,
            is_forward: false,
            span: one.span,
        }
    }

    /// A constant of a class or an enum; container constants become lowercased associated methods.
    pub fn class_constant(&mut self, one: &program::Const) -> Const {
        let copies = self.copies.len();
        let mut made = self.constant(one);
        if made.is_made {
            made.name = name(&one.name.to_lowercase());

            // One from a class above is that one, and no copy of it.
            if let ExprKind::ClassConst { of, name: which, .. } = &one.value.kind {
                self.copies.truncate(copies);
                made.value = class_accessor(&type_name(of), which);
                made.is_forward = true;
            }
        }
        made
    }

    /// The value of a name of the whole file.
    pub fn named_value(&self, one: &program::ConstRef, ty: &Type) -> (Expr, Rep) {
        let made = Expr::Name(crate::lower::names::path(&one.name, const_name));
        let value = if one.lazy { made.deref() } else { made };
        match ty {
            ty if ty.is_plain() => (value, Rep::Plain),
            _ if one.lazy => (value, Rep::Place),
            _ => (value, Rep::Slice),
        }
    }

    /// The value of a constant belonging to a class or an enum.
    pub fn class_const_value(&self, of: &str, which: &str, ty: &Type, lazy: bool) -> (Expr, Rep) {
        let owner = type_name(of);
        if lazy {
            let call = class_accessor(&owner, which);
            return if ty.is_plain() { (call.deref(), Rep::Plain) } else { (call, Rep::Ref) };
        }

        let made = Expr::Name(format!("{owner}::{}", const_name(which)));
        (made, if ty.is_plain() { Rep::Plain } else { Rep::Slice })
    }

    /// An enum with its methods.
    pub fn enumeration(&mut self, one: &program::Enum) -> Enum {
        let variants = enum_variants(self, one);
        let consts = one.consts.iter().map(|item| self.class_constant(item)).collect();
        let mut methods = self.methods(&one.methods, &one.name);
        let mut abilities =
            self.abilities(&one.name, &[], &mut methods, &one.kept, one.says, one.span);
        abilities.is_plain = one.ty.is_plain();
        let methods = methods.into_iter().map(|(_, method)| method).collect();

        // What Rust can do with every value of it.
        let union = one.ty.union().map(|of| {
            let compare_numbers =
                one.is_equal && of.members.iter().filter(|m| m.is_number()).count() > 1;
            if compare_numbers
                && of.members.contains(&Type::Int)
                && of.members.contains(&Type::Float)
            {
                self.needs(Helper::Exact);
            }

            let hash_numbers = compare_numbers && of.is_key;
            Union { compare_numbers, hash_numbers, ..Union::default() }
        });

        let manual = union.as_ref().is_some_and(|one| one.compare_numbers);
        let is_equal = one.is_equal && !one.says.equal && !manual;
        let mut asked = Vec::new();
        if one.ty.is_plain() {
            asked.push("Copy".to_owned());
        }
        if one.ty.is_key() && is_equal {
            asked.extend(["Eq", "Hash"].map(str::to_owned));
        }
        asked.extend(one.derives.clone());

        Enum {
            record: Default::default(),
            union,
            public: is_public(&one.name),
            name: type_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            can: self.derivable(&one.name, is_equal, &asked),
            abilities,

            consts,
            variants,
            is_shown: false,
            methods,
            span: one.span,
        }
    }

    /// `Shape::Circle { radius: value }`.
    pub fn variant(&mut self, of: &str, which: &str, args: &[program::Expr]) -> Expr {
        let parts = self.variants.get(&(of.to_owned(), which.to_owned())).cloned();
        if parts.as_ref().and_then(|fields| fields.first()).is_some_and(|field| field.name == "0") {
            let function = format!("{}::{}", type_name(of), variant_name(which));
            let args = args.iter().map(|arg| self.owned(arg)).collect();
            return Expr::Call { function, args };
        }

        let fields = parts.unwrap_or_default().into_iter().zip(args).map(|(part, arg)| {
            let value = self.owned(arg);
            let is_inside = part.ty.key() == Some(of) && matches!(part.ty, Type::Enum(_));
            let value = if is_inside { Expr::call("Box::new", value) } else { value };
            (name(&part.name), value)
        });

        let fields = fields.collect();
        Expr::Record { name: format!("{}::{}", type_name(of), variant_name(which)), fields }
    }
}

/// The variants of an enum with their lowered fields.
fn enum_variants(lowerer: &Lowerer, one: &program::Enum) -> Vec<Variant> {
    let part = |part: &Param, is_tuple: bool, span| {
        let field_name = name(&part.name);
        let local = lowerer.local_name(&part.name);
        let var_name = if is_tuple { format!("part_{}", part.name) } else { local.clone() };
        let repr_expr = has_bytes(&part.ty).then(|| {
            let place = if part.ty == one.ty {
                Expr::name(&var_name).method("as_ref", vec![])
            } else {
                Expr::name(&var_name)
            };
            wrap_bytes(place, &part.ty)
        });

        let ty =
            if part.ty == one.ty { format!("Box<{}>", owned(&part.ty)) } else { owned(&part.ty) };

        Field {
            public: false,
            name: field_name,
            local,
            written: part.name.clone(),
            ty,
            is_plain: part.ty != one.ty && part.ty.is_plain(),
            repr_expr,
            value: None,
            span: part.span.unwrap_or(span),
        }
    };

    one.variants
        .iter()
        .map(|variant| {
            let is_tuple = variant.parts.first().is_some_and(|p| p.name == "0");
            Variant {
                name: variant_name(&variant.name),
                written: variant.name.clone(),
                fields: variant.parts.iter().map(|one| part(one, is_tuple, variant.span)).collect(),
                span: variant.span,
            }
        })
        .collect()
}

/// The parts of every variant, by the names of its enum and its own.
pub fn variants_of(program: &program::Program) -> Vec<((String, String), Vec<Param>)> {
    let all = program.enums.iter().chain(&program.other_enums).flat_map(|one| {
        let variants = one.variants.iter();
        variants.map(|variant| ((one.name.clone(), variant.name.clone()), variant.parts.clone()))
    });
    all.collect()
}

/// Types that the file writes via `crn::Repr`, custom `__repr__` types, and quiet key functions.
pub struct ShownInfo {
    pub types: std::collections::BTreeSet<String>,
    pub distinct: std::collections::BTreeSet<String>,
    pub custom: std::collections::HashSet<String>,
    pub direct_keys: std::collections::HashMap<(Option<String>, String), Type>,
}

/// Initializes `ShownInfo` with custom `__repr__` types and quiet direct key functions.
pub fn shown_info(program: &program::Program) -> ShownInfo {
    let classes = program.classes.iter().chain(&program.others).filter(|c| c.says.repr);
    let enums = program.enums.iter().chain(&program.other_enums).filter(|e| e.says.repr);
    let custom = classes.map(|c| c.name.clone()).chain(enums.map(|e| e.name.clone())).collect();
    let direct_keys = direct_keys(program);
    ShownInfo { types: Default::default(), distinct: Default::default(), custom, direct_keys }
}

/// Quiet 1-argument functions and 0-argument `&self` methods eligible for direct `sort_by_key`.
fn direct_keys(
    program: &program::Program,
) -> std::collections::HashMap<(Option<String>, String), Type> {
    let mut found = std::collections::HashMap::new();
    let is_quiet = |one: &program::Function| {
        !one.is_async
            && one.generics.is_empty()
            && one.raises.is_empty()
            && one.lent.is_none()
            && matches!(
                one.body.as_slice(),
                [program::Stmt { kind: program::StmtKind::Return(Some(expr)), .. }]
                    if !expr.may_act_or_stop()
            )
    };

    for one in &program.functions {
        if is_quiet(one) && one.params.len() == 1 && one.params[0].mode == program::Mode::Read {
            found.insert((None, one.name.clone()), one.params[0].ty.clone());
        }
    }

    let mut add_methods = |owner: &str, ty: Type, methods: &[program::Function]| {
        for method in methods {
            if is_quiet(method)
                && method.contract.is_none()
                && method.receiver == Some(program::Mode::Read)
                && method.params.is_empty()
            {
                found.insert((Some(owner.to_owned()), method.name.clone()), ty.clone());
            }
        }
    };

    for class in program.classes.iter().filter(|c| c.generics.is_empty()) {
        add_methods(&class.name, Type::Class(class.name.clone(), Vec::new()), &class.methods);
    }
    for one in &program.enums {
        add_methods(&one.name, one.ty.clone(), &one.methods);
    }
    found
}

/// Whether any generic function in `program` writes values of a type parameter as text.
pub fn writes_open_text(program: &program::Program) -> bool {
    program.all_functions().any(|(one, _)| one.generics.iter().any(|one| one.can.text))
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
