//! A template keeps its literal strings and the values between them separate.

use crate::check::checker::{Checker, Head};
use crate::check::values::fitted;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Mode, Param};
use crate::source::Span;
use crate::syntax::tree::{FormatPart, TypeName};
use crate::types::{Type, TypeParam};

impl Checker {
    /// The fields of `Template[V]`. Only a template literal creates one.
    pub fn template_fields(&mut self) {
        let v = TypeParam { name: "V".to_owned(), ..TypeParam::default() };
        let fields = [("strings", Type::Str), ("values", Type::Param(Box::new(v.clone())))];

        let params = fields.map(|(name, ty)| Param {
            name: name.to_owned(),
            ty: Type::List(Box::new(ty)),
            mode: Mode::Read,
            boxed: false,
            is_open: false,
            is_view: false,
            passing: Default::default(),
            default: None,
            span: None,
        });

        self.open_classes.insert(Type::TEMPLATE.to_owned(), vec![v]);
        let head = Head { params: params.into(), is_class: true, ..Head::default() };
        self.heads.insert(Type::TEMPLATE.to_owned(), head);
    }

    /// A template says which values it accepts between the strings.
    pub fn template_type(&mut self, written: &TypeName) -> Type {
        let [item] = written.args.as_slice() else {
            let message = "a template says what its values are".to_owned();
            self.wrong_type(written.name.span, message, "one type", "Template[str]".to_owned());
            return Type::Broken;
        };
        let ty = self.type_of(item);
        self.can_keep(&ty, item.name.span);
        self.can_leave(&ty, item.name.span);
        Type::template(ty)
    }

    /// `t"..."`, with an empty string between adjacent holes and at either bare end.
    pub fn template(
        &mut self,
        parts: &[FormatPart],
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let item = wanted.and_then(|ty| ty.bare().template_item());
        let mut strings = Vec::new();
        let mut text = String::new();
        let mut values = Vec::new();
        let string = |s| Expr { kind: ExprKind::Text(s), ty: Type::Str, span };

        for part in parts {
            match part {
                FormatPart::Text(more) => text.push_str(more),
                FormatPart::Value { value, .. } => {
                    strings.push(string(std::mem::take(&mut text)));

                    values.push(match item {
                        Some(ty) if ty.bare().union().is_some() => {
                            let one = self.value_as(value, Some(ty));
                            self.in_template(one, ty)
                        }

                        Some(ty) => self.expected(value, ty, |given| {
                            format!("the template holds {ty}, and this is {given}")
                        }),
                        None => self.value(value),
                    });
                }
            }
        }

        strings.push(string(text));

        if self.missing_value(&values, "template") {
            return self.broken();
        }

        let ty = match item {
            Some(ty) => ty.clone(),
            None => self.infer_holes(&mut values, span),
        };
        if ty == Type::Broken {
            return self.broken();
        }

        Self::template_lists(strings, values, ty, span)
    }

    /// The two fresh lists consumed by the constructor, at distinct sites.
    fn template_lists(
        strings: Vec<Expr>,
        values: Vec<Expr>,
        ty: Type,
        span: Span,
    ) -> (ExprKind, Type) {
        let list = |items, item, span| Expr {
            kind: ExprKind::List(items),
            ty: Type::List(Box::new(item)),
            span,
        };
        let prefix = Span { start: span.start, end: span.start + 1 };
        let strings = list(strings, Type::Str, prefix);
        let values = list(values, ty.clone(), span);

        Self::from_sequences(strings, values, ty)
    }

    /// A template from its two private sequences.
    pub(super) fn from_sequences(strings: Expr, values: Expr, ty: Type) -> (ExprKind, Type) {
        let kind = ExprKind::Make {
            class: Type::TEMPLATE.to_owned(),
            args: vec![strings, values],
            left_out: vec![],
        };
        (kind, Type::template(ty))
    }

    /// The union of the actual types, without numeric promotion.
    fn infer_holes(&mut self, values: &mut Vec<Expr>, span: Span) -> Type {
        let mut members = Vec::new();
        let mut optional = false;
        for value in values.iter() {
            if value.ty == Type::Broken {
                return Type::Broken;
            }

            optional |= matches!(value.ty, Type::None | Type::Maybe(_));
            let ty = value.ty.bare();
            let parts = ty.union().map_or(std::slice::from_ref(ty), |u| &u.members);
            for part in parts {
                if part != &Type::None && !members.contains(part) {
                    members.push(part.clone());
                }
            }
        }

        let ty = self.hole_type(members, optional, span);
        let ty = if optional { ty.or_none() } else { ty };
        *values = std::mem::take(values).into_iter().map(|v| self.in_template(v, &ty)).collect();
        ty
    }

    /// A union or an optional already evaluated once can be widened when stored.
    fn in_template(&mut self, value: Expr, ty: &Type) -> Expr {
        let given = value.ty.bare();
        if let Some(wanted) = ty.bare().union() {
            let parts = given.union().map_or(std::slice::from_ref(given), |u| &u.members);
            let optional = matches!(value.ty, Type::Maybe(_));
            if (!optional || matches!(ty, Type::Maybe(_)))
                && (optional || given.union().is_some())
                && parts.iter().all(|t| wanted.members.contains(t))
            {
                return value;
            }
        }

        let value = fitted(value, ty);
        if !ty.takes(&value.ty) {
            let why = format!("the template holds {ty}, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, why);
        }
        value
    }

    /// A common type for all non-None values, including an existing union.
    fn hole_type(&mut self, members: Vec<Type>, optional: bool, span: Span) -> Type {
        match members.as_slice() {
            [ty] => ty.clone(),
            [] => {
                let hint = if optional { "Template[str | None]" } else { "Template[str]" };
                let wrong =
                    Diagnostic::new(Kind::Type, span, "nothing says what the template holds");
                let wrong = wrong.or("say it with the name", format!("page: {hint} = t\"...\""));
                self.found.push(wrong.or("if you need text", "f\"...\""));
                Type::Broken
            }

            _ if members.iter().all(Type::union_member) => self.closed_union(members, span),
            _ => {
                let message = "the template values need a common type".to_owned();
                self.wrong_type(
                    span,
                    message,
                    "say which one",
                    "page: Template[any Value] = t\"...\"".to_owned(),
                );
                Type::Broken
            }
        }
    }

    /// The repair when text stands where a template is needed.
    pub fn need_template(&mut self, value: &Expr, wanted: &Type) {
        let message = format!("{wanted} keeps its values separate, but this is str");
        self.wrong_type(value.span, message, "use a template", "t\"...\"".to_owned());
    }

    /// The repair when a template stands where text is needed.
    pub fn template_not_text(&mut self, span: Span) {
        let message = "a template keeps its values separate; this needs str".to_owned();
        self.wrong_type(span, message, "format the values", "f\"...\"".to_owned());
    }
}
