//! Moving qualified references inside a class blueprint when imported into another file.

use crate::check::near::blueprint::{Blueprint, BUILTIN, OWN};
use crate::check::near::moving::moved;
use crate::syntax::tree::{visit_class, Case, CaseKind, Expr, ExprKind, Name, TypeName, VisitMut};

/// Moves every qualified reference inside a blueprint as another file sees it via `path`.
pub fn moved_blueprint(path: &str, one: &Blueprint) -> Blueprint {
    let mut class = one.class.clone();
    let mut mover = Mover(path);
    visit_class(&mut class, &mut mover);

    Blueprint {
        class,
        source: one.source.clone(),
        blocked: one.blocked.clone(),
        blocked_defaults: one.blocked_defaults.clone(),
    }
}

/// Rewrites `self::` and `super::` references across a blueprint via `VisitMut`.
struct Mover<'a>(&'a str);

impl VisitMut for Mover<'_> {
    fn name(&mut self, name: &mut Name) {
        name.text = move_ref(self.0, &name.text);
    }

    fn type_name(&mut self, ty: &mut TypeName) {
        ty.name.text = move_ref(self.0, &ty.name.text);
    }

    fn expr(&mut self, expr: &mut Expr) {
        if let ExprKind::Name(name) = &mut expr.kind {
            *name = move_ref(self.0, name);
        }
    }

    fn case(&mut self, case: &mut Case) {
        if let CaseKind::Made { path, parts: _ } = &mut case.kind {
            if let Some(first) = path.first_mut() {
                first.text = move_ref(self.0, &first.text);
            }
        }
    }

    fn error_name(&mut self, name: &mut Name) {
        name.text = move_ref(self.0, &name.text);
    }
}

/// Moves one qualified reference via `path`, leaving local and builtin names untouched.
fn move_ref(path: &str, name: &str) -> String {
    if name.starts_with(BUILTIN) {
        return name.to_owned();
    }
    match name.strip_prefix(OWN) {
        Some(own) => moved(path, own),
        None if name.contains("::") => moved(path, name),
        None => name.to_owned(),
    }
}
