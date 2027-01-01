//! Errors that are a kind of others.

use crate::check::INIT;
use crate::form::declarations::file::File;
use crate::form::rust::{self, Expr, StmtKind};
use crate::form::words::repr_of_error;
use crate::layout;
use crate::program::{self, Class};
use crate::types::short;

impl File<'_> {
    /// What an error has because of the one above it, and because of those below.
    pub(super) fn error_family(&mut self, one: &Class) -> rust::ErrorFamily {
        if !one.is_error {
            return rust::ErrorFamily::default();
        }

        let is_open = self.program.open_errors.contains(&one.name.path);
        let through_parent = self.program.inherited_cause(one);

        rust::ErrorFamily {
            is_open,
            is_copied: self.program.copied_errors.contains(&one.name.path),
            is_caused: through_parent || self.program.changes_cause(&one.name.path),
            through_parent,
            clears: self.program.causes.cleared.contains(&one.name.path),
            in_python: self.program.needs.goes_to_python.then_some(one.is_python),
            says: self.program.needs.says_errors.then_some(match one.says {
                says if says.repr => "says",
                says if says.named => "named",
                _ => "shown",
            }),
            is_named: self.program.needs.says_errors && one.says.named,
            repr: repr_of_error(self.program, &one.name.path),
            written: short(&one.name).to_owned(),
            kind: layout::kind_name(&one.name),
            cause: free(self, one, "cause"),
            slot: free(self, one, "below"),
            asked: if is_open { self.asked_below(one) } else { Vec::new() },
            above: self.error_above(one),
        }
    }

    /// The nearest error above, where this one ever stands in its place.
    fn error_above(&mut self, one: &Class) -> Option<rust::ErrorAbove> {
        let program = self.program;
        let find = |name: &str| {
            program.classes.iter().chain(&program.others).find(|class| class.name.path == name)
        };
        let open = |of: &&str| one.is_error && program.open_errors.contains(*of);
        let line: Vec<&Class> = program.above(one).take_while(open).filter_map(find).collect();
        let (nearest, others) = line.split_first()?;

        let fields = self.fields(&nearest.fields, nearest.span, None);
        Some(rust::ErrorAbove {
            ty: layout::data_name(&nearest.name),
            kind: layout::kind_name(&nearest.name),
            fields: fields.into_iter().map(|field| field.name).collect(),
            asked: self.asked_below(nearest),
            others: others.iter().map(|of| layout::data_name(&of.name)).collect(),
        })
    }

    /// The heads of the methods that the error in the place of this one does.
    fn asked_below(&mut self, one: &Class) -> Vec<rust::Function> {
        let methods = one.methods.iter().filter(|method| is_asked(method));
        methods.map(|method| self.head(method, Some(&one.name))).collect()
    }

    /// Begins each method of an open error with a question to the one in its place.
    pub(super) fn asks_below(
        &self,
        one: &Class,
        mut methods: Vec<rust::Function>,
    ) -> Vec<rust::Function> {
        if !self.program.open_errors.contains(&one.name.path) {
            return methods;
        }

        let slot = free(self, one, "below");
        let is_asked = |made: &rust::Function| {
            one.methods
                .iter()
                .any(|method| is_asked(method) && layout::method_name(&method.name) == made.name)
        };
        for made in methods.iter_mut().filter(|made| is_asked(made)) {
            let args: Vec<_> = made.params.iter().map(|param| param.name.as_str()).collect();
            let call = format!("__below.{}({})", made.name, args.join(", "));
            let ask = match made.receiver {
                Some("&mut self") => format!(
                    "if let Some(mut __below) = self.__whole() {{ let made = {call}; __below.__refill(self); self.{slot} = Some(__below); return made; }}"
                ),
                _ => format!("if let Some(__below) = self.__whole() {{ return {call}; }}"),
            };
            let kind = StmtKind::Last(Expr::name(&ask));
            made.body.insert(0, rust::Stmt { kind, span: made.span });
        }
        methods
    }
}

/// A name for a field that Rust needs besides those of the program.
fn free(file: &File, one: &Class, name: &str) -> String {
    let mut free = name.to_owned();
    while file.fields(&one.fields, one.span, None).iter().any(|field| field.name == free) {
        free.push('_');
    }
    free
}

/// Whether the error at hand decides which method runs, also where the language calls it.
fn is_asked(method: &program::Function) -> bool {
    let is_method = method.above_of.is_none() && method.receiver.is_some();
    let is_simple = !method.is_async && !method.yields && method.lent.is_none();
    let is_own = method.contract.is_none() && method.generics.is_empty();
    is_method && is_simple && is_own && method.name != INIT
}
