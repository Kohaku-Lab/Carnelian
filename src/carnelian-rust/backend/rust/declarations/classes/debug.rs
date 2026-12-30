//! Shared objects as a Rust caller sees them through `Debug`.

use crate::backend::rust::text::Rust;
use crate::lower::forms::Struct;

/// A handle shows the name and fields of its class.
pub fn handle(out: &mut Rust, one: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    let (name, args) = (&one.name, &one.abilities.args);
    let holds = &one.abilities.holds;
    line(0, &format!("impl{holds} std::fmt::Debug for {name}{args}"));
    if !args.is_empty() {
        line(0, "where");
        for arg in args[1..args.len() - 1].split(", ") {
            line(1, &format!("{arg}: std::fmt::Debug,"));
        }
    }

    line(0, "{");
    line(1, "fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {");
    if !one.fields.is_empty() {
        line(2, "let data = self.0.borrow();");
    }

    line(2, &format!("out.debug_struct(\"{}\")", name.trim_start_matches("r#")));
    for field in &one.fields {
        let label = field.name.trim_start_matches("r#");
        line(3, &format!(".field(\"{label}\", &data.{})", field.name));
    }
    line(3, ".finish()");
    line(1, "}");
    line(0, "}\n");
}
