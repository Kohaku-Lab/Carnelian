//! Constructors of Rust variants that hold an owned text representation.

use crate::check::checker::{Checker, Head};
use crate::imports::Shape;
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A single text field with a concrete conversion from String in the defining crate.
    pub fn variant_input(&mut self, head: &Head, args: &[tree::Arg]) -> Option<Box<Expr>> {
        let ([param], [arg]) = (head.params.as_slice(), args) else { return None };
        let Type::Rust(field) = &param.ty else { return None };
        if !matches!(head.gives, Type::Rust(_)) || !field.args.is_empty() {
            return None;
        }
        let path = &field.path;
        if self.converted_argument(path, &Type::Str, None) != Ok(Shape::OwnText) {
            return None;
        }

        let input = self.value_as(&arg.value, Some(&param.ty));
        if input.ty != Type::Str {
            return Some(Box::new(input));
        }
        let span = input.span;
        let call = RustCall {
            name: RustName::OfType(path.clone(), None, "from".to_owned()),
            of: None,
            args: vec![input],
            takes: vec![Shape::OwnText],
            gives: Shape::Type(path.clone(), Vec::new()),

            is_async: false,
            receiver: None,
            raises: false,
            types: Vec::new(),
            looks_into: Vec::new(),
            temporary: None,
            borrows: Vec::new(),
            must_use: None,
            exits: false,
        };
        let kind = ExprKind::Rust(Box::new(call));
        Some(Box::new(Expr { kind, ty: param.ty.clone(), span }))
    }
}
