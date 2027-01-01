//! Names in a blueprint, written so that they mean the same in every file.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::near::blueprint::{BUILTIN, OWN};
use crate::program::is_public;
use crate::syntax::tree::{Case, CaseKind, Expr, ExprKind, Name, TypeForm, TypeName, VisitMut};
use crate::types::builtins::{Function, ERRORS};
use crate::types::{short, Size, Type};

/// The collections, which are types and functions.
const COLLECTIONS: [&str; 5] = ["list", "dict", "set", "tuple", "Template"];

/// Writes where each name comes from that is not given in the class itself.
pub struct Qualify<'a> {
    pub checker: &'a Checker,
    /// The types that the class and the function at hand leave open.
    pub open: HashSet<String>,
    /// The names that mean something of the function at this line.
    pub locals: HashSet<String>,
    /// The same around each `lambda` and comprehension that this value stands in.
    pub around: Vec<HashSet<String>>,
    /// Why the part at hand cannot go to another file.
    pub why: Option<String>,
}

impl Qualify<'_> {
    /// Notes why something cannot go to another file. The first reason counts.
    pub fn blocks(&mut self, why: String) {
        self.why.get_or_insert(why);
    }

    /// A name that is not one of the function: of the file, or of the language.
    fn value_name(&mut self, name: &mut String) {
        let is_builtin = Function::named(name).is_some()
            || Size::named(name).is_some()
            || Type::named(name).is_some()
            || COLLECTIONS.contains(&name.as_str());

        if self.is_of_file(name) {
            self.item_name(name);
        } else if is_builtin {
            name.insert_str(0, BUILTIN);
        }
    }

    /// A name of the file: `self::name`, or the path to the file that it comes from.
    fn item_name(&mut self, name: &mut String) {
        if name.contains("::") || ERRORS.contains(&name.as_str()) || name == "Exception" {
            return;
        }

        // The class above says to Python what it is, and not this one.
        if self.checker.python_error(name).is_some() {
            return;
        }

        let full = self.checker.full(name);
        if self.checker.taken.contains_key(name) {
            self.blocks(format!("uses `{name}` from a Rust crate"));
        } else if !is_public(short(&full)) {
            self.blocks(format!("uses `{name}`, which stays in its file"));
        } else if self.checker.near.contains_key(name) {
            *name = full;
        } else if self.is_of_file(name) {
            name.insert_str(0, OWN);
        }
    }

    /// Whether the file declares or imports something with this name.
    fn is_of_file(&self, name: &str) -> bool {
        let known = self.checker;
        known.taken.contains_key(name)
            || known.near.contains_key(name)
            || known.heads.contains_key(name)
            || known.consts.contains_key(name)
            || known.enums.contains_key(name)
            || known.traits.contains_key(name)
            || known.written_types.contains_key(name)
    }
}

impl VisitMut for Qualify<'_> {
    fn new_name(&mut self, name: &mut Name) {
        self.locals.insert(name.text.clone());
    }

    fn error_name(&mut self, name: &mut Name) {
        self.item_name(&mut name.text);
    }

    fn type_name(&mut self, ty: &mut TypeName) {
        let name = &ty.name.text;
        let is_known = self.open.contains(name)
            || Type::named(name).is_some()
            || COLLECTIONS.contains(&name.as_str())
            || name == "Self";
        if !is_known && matches!(ty.form, TypeForm::Named | TypeForm::Any) {
            self.item_name(&mut ty.name.text);
        }
    }

    fn expr(&mut self, expr: &mut Expr) {
        match &mut expr.kind {
            ExprKind::Name(name) if !self.locals.contains(name) => self.value_name(name),
            ExprKind::Attribute { of, name } => {
                let is_private = !is_public(&name.text) && !name.text.starts_with("__");
                if is_private && of.name() != Some("self") && !of.is_super() {
                    self.blocks(format!("accesses `{}`, which stays in its file", name.text));
                }
            }
            kind if has_own_names(kind) => self.around.push(self.locals.clone()),
            _ => {}
        }
    }

    fn leave_expr(&mut self, expr: &mut Expr) {
        if has_own_names(&expr.kind) {
            self.locals = self.around.pop().unwrap_or_default();
        }
    }

    fn case(&mut self, case: &mut Case) {
        if let CaseKind::Made { path, .. } = &mut case.kind {
            self.item_name(&mut path[0].text);
        }
    }
}

/// Whether the names given in a value end with it.
fn has_own_names(kind: &ExprKind) -> bool {
    matches!(
        kind,
        ExprKind::Lambda(_)
            | ExprKind::Comprehension(_)
            | ExprKind::Generator(_)
            | ExprKind::SetComprehension(_)
            | ExprKind::DictComprehension(_)
    )
}
