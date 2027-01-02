//! What stands above a function and wraps it.

use crate::form::declarations::file::File;
use crate::form::declarations::functions::{callback, result};
use crate::form::rust;
use crate::layout;
use crate::program;

impl File<'_> {
    /// The decorators above a function, and what converts between their errors and its own.
    pub(super) fn decorators(
        &self,
        one: &program::Function,
        params: &[rust::Param],
        error: Option<&str>,
    ) -> Vec<String> {
        one.decorators.iter().map(|(name, failure)| {
            let name = layout::function_path(name);
            let Some(other) = failure.as_ref().filter(|_| name.contains("::")) else { return name };
            let far = layout::type_name(other);
            if error.is_none_or(|own| own == far) {
                return name;
            }

            let local_ty = callback(params, result(one, error).as_deref());
            let remote_ty = callback(params, result(one, Some(&far)).as_deref());
            let args = (0..params.len()).map(|i| format!("a{i}")).collect::<Vec<_>>().join(", ");

            let history = self.program.needs.parse_history;
            let [forward, backward] =
                [false, true].map(|back| self.errors.adapter(&one.name, other, back, history));
            format!("(|work: &{local_ty}| -> {local_ty} {{\n\
                let work = work.clone();\n\
                let input: {remote_ty} = std::rc::Rc::new(move |{args}| work({args}).map_err({forward}));\n\
                let output = {name}(&input);\n\
                std::rc::Rc::new(move |{args}| output({args}).map_err({backward}))\n\
            }})")
        }).collect()
    }
}
