//! Copies of objects that have nothing in common with them.

use crate::backend::rust::text::Rust;
use crate::form::rust::{Enum, Struct};
use crate::layout::copy_name;
use crate::source::Span;

/// Writes how an object is copied with everything in it.
pub fn of_class(out: &mut Rust, one: &Struct, common: bool) {
    let (name, args) = (&one.data, &one.abilities.args);
    let generics = one.abilities.generics.replace(": Clone", ": Clone + carnelian_std::Apart");
    if !one.links.is_empty() {
        super::recursive::copy(out, one, &generics);
    }

    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl{generics} carnelian_std::Apart for {name}{args} {{"));
    line(1, "fn apart(&self) -> Self {");

    if one.links.is_empty() {
        let fields = one.fields.iter().map(|field| {
            let field = &field.name;
            format!("{field}: carnelian_std::Apart::apart(&self.{field})")
        });

        let fields = fields.collect::<Vec<_>>().join(", ");
        line(2, &format!("Self {{ {fields} }}").replace("{  }", "{}"));
    } else {
        let take = if one.owns_parts { "crn::own::alone" } else { "crn::alone" };
        line(2, &format!("{take}(self.__crn_copy(None).0).expect(\"a fresh root\")"));
    }
    line(1, "}");
    line(0, "}");

    if one.is_shared && !common {
        let handle = &one.name;
        line(0, &format!("\nimpl{generics} carnelian_std::Apart for {handle}{args} {{"));
        line(1, "fn apart(&self) -> Self {");
        if one.links.is_empty() {
            line(2, "Self::from(carnelian_std::Apart::apart(&*self.borrow()))");
        } else {
            line(2, "self.borrow().__crn_copy(Some(self))");
        }
        line(1, "}");
        line(0, "}");
    }
}

/// Writes how one of an enum is copied with everything in it.
pub fn of_enum(out: &mut Rust, one: &Enum) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl carnelian_std::Apart for {} {{", one.name));
    line(1, "fn apart(&self) -> Self {");
    line(2, "match self {");

    for variant in &one.variants {
        let names: Vec<&str> = variant.fields.iter().map(|field| field.name.as_str()).collect();
        let copies: Vec<String> = names
            .iter()
            .map(|name| format!("{name}: carnelian_std::Apart::apart({name})"))
            .collect();
        let name = &variant.name;

        match names.is_empty() {
            true => line(3, &format!("Self::{name} => Self::{name},")),
            false => {
                let (names, copies) = (names.join(", "), copies.join(", "));
                line(3, &format!("Self::{name} {{ {names} }} => Self::{name} {{ {copies} }},"));
            }
        }
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Copies a trait object into a new shared pointer through its concrete type.
pub fn of_any(out: &mut Rust, name: &str, word: &str, span: Span) {
    // An object may have several such traits.
    let method = copy_name(name);
    let allow =
        if crate::layout::is_lower_type(name) { "#[allow(non_camel_case_types)]\n" } else { "" };

    let text = format!(
        "\
/// An independent copy of any `{name}`.
{allow}{word}trait {name}Apart {{
    /// The copy.
    fn {method}(&self) -> std::rc::Rc<dyn {name}>;
}}

impl<T: {name} + carnelian_std::Apart> {name}Apart for T {{
    fn {method}(&self) -> std::rc::Rc<dyn {name}> {{
        std::rc::Rc::new(carnelian_std::Apart::apart(self))
    }}
}}

impl carnelian_std::ApartRc for dyn {name} {{
    /// A separate object of the same kind.
    fn apart_rc(&self) -> std::rc::Rc<Self> {{
        self.{method}()
    }}
}}"
    );
    out.line(0, "", None);
    out.line(0, &text, Some(span));
}
