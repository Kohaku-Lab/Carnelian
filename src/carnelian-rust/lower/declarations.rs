//! Functions.

use std::collections::BTreeSet;

use crate::lower::forms::{Function, Helper, Module, Param};
use crate::lower::names::name;
use crate::lower::types::owned;
use crate::program::{self, Program};
use crate::source::SourceFile;
use crate::types::Type;

/// The file a program comes from, and the helpers it needs so far.
pub struct Lowerer<'a> {
    pub file: &'a SourceFile,
    pub helpers: BTreeSet<Helper>,
}

/// The Rust of a program that has no mistake.
pub fn lower(program: &Program, file: &SourceFile) -> Module {
    let mut lowerer = Lowerer { file, helpers: BTreeSet::new() };
    let functions = program.functions.iter().map(|one| lowerer.function(one)).collect();

    Module { functions, helpers: lowerer.helpers }
}

impl Lowerer<'_> {
    /// A function with its body.
    fn function(&mut self, function: &program::Function) -> Function {
        let params = function.params.iter().map(param).collect();
        let gives = match &function.gives {
            Type::None => None,
            ty => Some(owned(ty)),
        };

        Function {
            public: function.is_public(),
            name: name(&function.name),
            params,
            gives,
            body: self.body(&function.body),
            span: function.span,
        }
    }
}

/// A parameter.
fn param(one: &program::Param) -> Param {
    Param { name: name(&one.name), ty: owned(&one.ty) }
}
