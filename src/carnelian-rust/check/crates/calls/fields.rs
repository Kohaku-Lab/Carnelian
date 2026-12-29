//! Fields of values from crates.

use crate::check::checker::Checker;
use crate::check::crates::calls::Called;
use crate::check::crates::Written;
use crate::imports::{Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustName};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// What a field of a crate's type holds, if everybody can read it.
    pub fn rust_field(&self, of: &Type, name: &str) -> Option<Shape> {
        let Type::Rust(one) = of else {
            return None;
        };
        self.type_at(&one.path)?.fields.get(name).cloned()
    }

    /// `of.name`, which is read like a method that takes nothing and lends what it gives.
    pub fn read_field(
        &mut self,
        of: Expr,
        name: &tree::Name,
        gives: Shape,
        whole: &tree::Expr,
    ) -> (ExprKind, Type) {
        let one = of.ty.foreign().cloned().unwrap_or_default();
        let open = self.type_at(&one.path).map(|one| one.open.clone()).unwrap_or_default();
        let known = open.into_iter().zip(one.args).collect();

        let signature = Signature {
            is_async: false,
            receiver: Some(Receiver::Looks),
            generics: Vec::new(),
            open: Vec::new(),
            params: Vec::new(),
            gives,
            raises: None,
            lends: Vec::new(),
            lends_itself: true,
        };

        let path = RustName::Field(name.text.clone());
        let called = Called { path, name: &name.text, of: Some(of), known };
        let written = Written { args: &[], brackets: None, wanted: None, call: whole };
        self.call_rust(called, &Ok(signature), written)
    }
}
