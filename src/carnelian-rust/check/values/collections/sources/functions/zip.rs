//! Parallel sources and their optional length check.

use crate::check::checker::Checker;
use crate::check::values::collections::sources::Part;
use crate::program::Source;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Two or more sources followed by an optional keyword-only `strict` flag.
    pub(in crate::check::values::collections::sources) fn zip(
        &mut self,
        args: &[tree::Arg],
    ) -> Option<(Source, Part)> {
        let (inputs, strict) = match args {
            [inputs @ .., last] if last.name.as_ref().is_some_and(|n| n.text == "strict") => {
                (inputs, Some(&last.value))
            }
            _ => (args, None),
        };
        if inputs.len() < 2 || inputs.iter().any(|arg| arg.name.is_some()) {
            return None;
        }

        let (sources, parts) = inputs.iter().map(|arg| self.source(&arg.value)).unzip();
        let strict = strict.map(|flag| {
            let why = |ty: &Type| format!("`strict` takes a bool, not {ty}");
            Box::new(self.expected(flag, &Type::Bool, why))
        });
        Some((Source::Zip(sources, strict), Part::Several(parts)))
    }
}
