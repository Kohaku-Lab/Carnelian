//! The errors that came before one, as each error keeps them.

use crate::backend::rust::text::Rust;
use crate::form::rust::{ErrorSet, Module, Struct};

/// What every error can do with those before it. `NAME` is the error, `PRIOR` the type of one
/// before it, `SHOWN` one of them to look at, and `KEPT` the error as one of them.
const METHODS: [&str; 22] = [
    "",
    "#[allow(dead_code)]",
    "impl NAME {",
    "    pub fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {",
    "        EARLIER.iter().map(|value| SHOWN)",
    "    }",
    "    #[doc(hidden)]",
    "    pub fn __history(self) -> Vec<crn::PRIOR> {",
    "WHOLE",
    "        let mut history = self.__prior.clone();",
    "        history.insert(0, KEPT);",
    "        history",
    "    }",
    "",
    "    #[doc(hidden)]",
    "    pub fn __during(mut self, mut earlier: Vec<crn::PRIOR>, append: bool) -> Self {",
    "INSIDE",
    "        if append { self.__prior.append(&mut earlier); }",
    "        else { earlier.append(&mut self.__prior); self.__prior = earlier; }",
    "        self",
    "    }",
    "}",
];

/// The type of an error that came before `one`.
fn prior(one: &Struct) -> &'static str {
    if one.local_cause {
        "LocalPrior"
    } else {
        "Prior"
    }
}

/// Writes the field with the errors before this one. Gives how a new error fills it.
pub fn field(out: &mut Rust, one: &Struct) -> String {
    out.line(1, &format!("__prior: Vec<crn::{}>,", prior(one)), Some(one.span));
    "__prior: Vec::new(), ".to_owned()
}

/// Writes what an error can do with those before it.
pub fn methods(out: &mut Rust, one: &Struct) {
    let name = &one.name;
    let (shown, kept) = if one.local_cause {
        ("value.error()", "crn::LocalPrior::Local(std::rc::Rc::new(self))")
    } else {
        ("value.as_ref() as _", "std::sync::Arc::new(self)")
    };

    // One in the place of this error has those before it.
    let slot = &one.error.slot;
    let (earlier, whole, inside) = match one.error.is_open {
        true => (
            format!("self.{slot}.as_ref().map_or(&self.__prior[..], |one| one.__earlier())"),
            "        if let Some(one) = self.__whole() { return one.__history(); }".to_owned(),
            format!("        if let Some(one) = self.__whole() {{ self.{slot} = Some(one.__during(earlier, append)); return self; }}"),
        ),
        false => ("self.__prior".to_owned(), String::new(), String::new()),
    };

    let is_said = |line: &&&str| one.error.is_open || !["WHOLE", "INSIDE"].contains(*line);
    let lines = METHODS.iter().filter(is_said).map(|line| match *line {
        "WHOLE" => whole.as_str(),
        "INSIDE" => inside.as_str(),
        line => line,
    });
    let code: Vec<_> = lines.collect();

    let code = code.join("\n").replace("EARLIER", &earlier);
    let code = code.replace("SHOWN", shown).replace("KEPT", kept);
    let code = code.replace("PRIOR", prior(one)).replace("NAME", name);
    out.line(0, &code, Some(one.span));
    if one.local_cause {
        return;
    }

    connection(out, name, Some(one.span));
}

/// Implements the cleanup protocol of the caller for an error with shared history.
pub fn connection(out: &mut Rust, name: &str, origin: Option<crate::source::Span>) {
    let traits = format!(
        "\
impl crn::Pending for {name} {{
    fn error(&self) -> &dyn std::error::Error {{ self }}
    fn history(self) -> Vec<crn::Prior> {{ self.__history() }}
}}
impl crn::Cleanup for {name} {{
    fn earlier(self, history: Vec<crn::Prior>) -> Self {{ self.__during(history, false) }}
}}"
    );
    out.line(0, &traits, origin);
}

/// Writes the same for a type that is one of several errors.
pub fn set(out: &mut Rust, one: &ErrorSet, module: &Module) {
    let (name, origin) = (&one.name, Some(one.span));
    let each = |f: fn(&str) -> String| one.errors.iter().map(|(e, _)| f(e)).collect::<String>();
    let is_kept = |ty: &str| {
        matches!(ty, "std::io::Error" | "__crn_std::sqlite::SqliteError")
            || module.structs.iter().any(|s| s.is_error && !s.local_cause && s.name == ty)
    };

    if one.cleanup {
        let arms =
            each(|e| format!("Self::{e}(v) => Self::{e}(crn::Cleanup::earlier(v, history)),"));
        let text = format!("impl crn::Cleanup for {name} {{ fn earlier(self, history: Vec<crn::Prior>) -> Self {{ match self {{ {arms} }} }} }}");
        out.line(0, &text, origin);
    }

    if module.needs.contexts && one.errors.iter().all(|(_, ty)| is_kept(ty)) {
        let borrow = each(|e| format!("Self::{e}(value) => value,"));
        let take = each(|e| format!("Self::{e}(value) => crn::Pending::history(value),"));
        let text = format!(
            "\
impl crn::Pending for {name} {{
    fn error(&self) -> &dyn std::error::Error {{ match self {{ {borrow} }} }}
    fn history(self) -> Vec<crn::Prior> {{ match self {{ {take} }} }}
}}"
        );
        out.line(0, &text, origin);
    }
}
