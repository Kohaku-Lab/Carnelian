//! The Python calls whose data must stay under the interpreter lock.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::program::{containers, is_container, Detaching, Function, Program, Reason};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// Keep shared handles under the GIL, including in helpers called by an export.
    pub(super) fn python_threads(&mut self, program: &mut Program) {
        if self.pythons.is_empty() && !program.functions.iter().any(|one| one.is_python) {
            return;
        }
        program.needs.goes_to_python = true;

        for class in program.classes.iter().filter(|one| one.is_python && !one.is_error) {
            program.needs.copies_deeply = true;
            if class.releases == Some(true) {
                self.needs_gil(&class.name, class.span);
            }

            for field in &class.fields {
                if let Some(bad) = self.unprotected(&field.ty) {
                    let message = format!(
                        "`{}.{}` holds {bad}, which Python cannot share between threads",
                        class.name, field.name
                    );
                    self.wrong_type(
                        field.span.unwrap_or(class.span),
                        message,
                        "keep ordinary data",
                        "str, int or a list".to_owned(),
                    );
                }
            }
        }

        program.buffers = crate::program::Buffers::plan(program, &self.own_source);
        let detaching = Detaching::new(program);
        for function in program.functions.iter_mut().filter(|one| one.is_python) {
            let borrows = program.buffers.get(&function.name).is_some_and(|p| p.borrows());
            if borrows && function.releases == Some(true) {
                let why = Reason { what: "borrows a Python array".into(), span: function.span };
                self.keeps_gil(&function.name, &why);
                continue;
            }

            let kept = detaching.kept(function);
            if let (Some(reason), Some(true)) = (&kept, function.releases) {
                self.keeps_gil(&function.name, reason);
            }

            let is_asked = function.releases.unwrap_or_else(|| detaching.is_long(&function.name));
            function.detaches = kept.is_none() && is_asked;
            if kept.is_some() || is_nested(function) {
                function.releases = Some(false);
            }
        }
    }

    /// The repair for a request to release the GIL that something in the function rules out.
    fn keeps_gil(&mut self, name: &str, reason: &Reason) {
        let message = format!("`{name}` {} and needs Python's GIL", reason.what);
        self.wrong_type(
            reason.span,
            message,
            "omit `release_gil=True`",
            format!("export {name} to python"),
        );
    }

    /// The repair for an explicit request to release the GIL around shared data.
    fn needs_gil(&mut self, name: &str, span: Span) {
        let message = format!("`{name}` uses a shared object and needs Python's GIL");
        self.wrong_type(
            span,
            message,
            "omit `release_gil=True`",
            format!("export {name} to python"),
        );
    }

    /// Find a field with thread affinity, even inside a private or recursive type.
    fn unprotected(&self, ty: &Type) -> Option<Type> {
        let mut seen = HashSet::new();
        let mut pending = vec![ty.clone()];
        while let Some(one) = pending.pop() {
            let one = one.held().clone();
            if !seen.insert(one.clone()) {
                continue;
            }

            match &one {
                Type::Class(name, _) => {
                    let Some(head) = self.heads.get(&name.path) else { return Some(one) };
                    pending.extend(head.params.iter().map(|field| self.inside(&one, &field.ty)));
                }
                Type::Enum(info) => {
                    let Some(variants) = self.variants.get(&info.name) else { return Some(one) };
                    pending.extend(
                        variants.iter().flat_map(|(_, h)| h.params.iter().map(|p| p.ty.clone())),
                    );
                }

                Type::List(item) | Type::Set(item) | Type::Maybe(item) => {
                    pending.push((**item).clone())
                }
                Type::Dict(key, value) => pending.extend([(**key).clone(), (**value).clone()]),
                Type::Tuple(items) => pending.extend(items.iter().cloned()),
                Type::Rust(_) | Type::Any(..) | Type::Function(_) | Type::Param(_) => {
                    return Some(one)
                }
                _ => {}
            }
        }
        None
    }
}

/// Whether a container of the head has another one in it, or stands in something else.
fn is_nested(one: &Function) -> bool {
    let types = one.params.iter().map(|arg| &arg.ty).chain([&one.gives]);
    types.into_iter().any(|ty| containers(ty) > usize::from(is_container(ty)))
}
