//! A class's Rust data and the handle shared by its callers.

use crate::backend::rust::declarations::classes::shown::shown;
use crate::backend::rust::declarations::classes::written::{
    default_new, has_lower_type_param, pointer,
};
use crate::backend::rust::declarations::functions::{function, head};
use crate::backend::rust::text::Rust;
use crate::form::rust::{Function, Param, Pointers, Struct};
use crate::layout::has_upper;

/// The default value of a class or a shared handle.
pub fn default_for(out: &mut Rust, one: &Struct, name: &str, body: &str) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    if has_lower_type_param(args) {
        line(0, "#[allow(non_camel_case_types)]");
    }
    line(0, &format!("\nimpl{generics} Default for {name}{args} {{"));
    line(1, "fn default() -> Self {");
    line(2, body);
    line(1, "}");
    line(0, "}");
}

/// The data constructor uses a handle when the initializer calls methods on `self`.
pub fn data(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    if has_lower_type_param(args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }
    out.line(0, &format!("impl{generics} {}{args} {{", one.data), origin);

    match &one.maker {
        Some(maker) if one.makes_data => function(out, 1, maker),
        Some(maker) => maker_of_data(out, one, maker),
        None => default_new(out, one),
    }

    if one.ordered_fields {
        let args = one.fields.iter().map(|f| format!("{}: {}", f.local, f.ty));
        let args = args.collect::<Vec<_>>().join(", ");
        let fields = one.fields.iter().map(|f| f.with_local()).collect::<Vec<_>>().join(", ");
        out.line(1, &format!("pub(crate) fn __from_fields({args}) -> Self {{"), origin);
        out.line(2, &format!("Self {{ {fields} }}"), origin);
        out.line(1, "}", origin);
    }

    // What a method does is with the data, for an object that stands anywhere.
    for method in &one.methods {
        let Some(ty) = &method.anywhere else { continue };
        let this = Param { mutable: false, name: "this".to_owned(), ty: ty.clone() };
        let params = std::iter::once(this).chain(method.params.iter().cloned()).collect();
        out.line(0, "", None);
        function(out, 1, &Function { receiver: None, params, ..method.clone() });
    }
    out.line(0, "}\n", origin);
}

/// The method of a pointer, which only hands that on.
pub fn passes_on(out: &mut Rust, one: &Struct, method: &Function) {
    let origin = Some(method.span);
    let names = method.params.iter().map(|param| param.name.as_str());
    let args = std::iter::once("self").chain(names).collect::<Vec<_>>().join(", ");
    let mut head_of = method.clone();
    head_of.params.iter_mut().for_each(|param| param.mutable = false);

    if method.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(&head_of)), origin);
    out.line(2, &format!("{}::{}({args})", one.data, method.name), origin);
    out.line(1, "}", origin);
}

/// A handle built from the data that a custom initializer returns.
pub fn from_data(out: &mut Rust, one: &Struct, maker: &Function) {
    let origin = Some(one.span);
    let names = maker.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    let call = format!("{}::new({})", one.data, names.join(", "));
    let body =
        if maker.raises { format!("{call}.map(Self::from)") } else { format!("{call}.into()") };
    if maker.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(maker)), origin);
    out.line(2, &body, origin);
    out.line(1, "}", origin);
}

/// Makes the data by the initializer of the handle, which it then leaves.
fn maker_of_data(out: &mut Rust, one: &Struct, maker: &Function) {
    let origin = Some(one.span);
    let names = maker.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    let call = format!("{}::new({})", one.name, names.join(", "));
    let mut signature = maker.clone();
    signature.body.clear();
    out.line(1, &format!("{} {{", head(&signature)), origin);

    let is_spelled = out.pointers == Pointers::Spelled;
    let take = |object: &str| {
        let last = "expect(\"the new object is shared\")";
        match (is_spelled, one.owns_parts) {
            (true, _) => format!("std::rc::Rc::into_inner({object}.0).{last}.into_inner()"),
            (_, true) => format!("crn::own::alone({object}.0).{last}"),
            _ => format!("crn::alone({object}.0).{last}"),
        }
    };

    let body =
        if maker.raises { format!("{call}.map(|object| {})", take("object")) } else { take(&call) };
    out.line(2, &body, origin);
    out.line(1, "}", origin);
}

/// A handle uses the same parameters and the same errors as the data constructor.
pub fn new(out: &mut Rust, one: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    let mut params = Vec::new();
    let mut args = Vec::new();
    for field in one.fields.iter().filter(|one| one.value.is_none()) {
        params.push(format!("{}: {}", field.local, field.ty));
        args.push(field.local.as_str());
    }

    if args.iter().any(|name| has_upper(name)) {
        line(1, "#[allow(non_snake_case)]");
    }
    line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")));
    line(2, &format!("{}::new({}).into()", one.data, args.join(", ")));
    line(1, "}");
}

/// Wrapping data shares its fields. Formatting it shows the data, not the wrapper.
pub fn forward(out: &mut Rust, one: &Struct) {
    let made = match (out.pointers, one.owns_parts) {
        (Pointers::Spelled, true) => "Self(carnelian_std::own::Root::new(data))",
        (Pointers::Spelled, false) => "Self(std::rc::Rc::new(std::cell::RefCell::new(data)))",
        (_, true) => "Self(crn::own::shared(data))",
        (_, false) => "Self(crn::shared(data))",
    };

    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    let (name, data) = (&one.name, &one.data);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };

    line(0, &format!("{allow}impl{holds} From<{data}{args}> for {name}{args} {{"));
    line(1, &format!("fn from(data: {data}{args}) -> Self {{"));
    line(2, made);
    line(1, "}");
    line(0, "}\n");

    if one.can.iter().any(|ability| ability == "Debug") {
        line(0, &format!("{allow}impl{holds} std::fmt::Debug for {name}{args}"));
        line(0, &format!("where {data}{args}: std::fmt::Debug {{"));
        line(1, "fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {");
        line(2, "std::fmt::Debug::fmt(&*self.0.borrow(), out)");
        line(1, "}");
        line(0, "}\n");
    }

    for ability in &one.can {
        match ability.as_str() {
            "serde::Serialize" => serialize(out, one),
            "serde::Deserialize" => deserialize(out, one),
            "clap::Parser" => parser(out, one),
            _ => (),
        }
    }
}

/// What an object needs to leave its pointer, and to be shown without one.
pub fn alone(out: &mut Rust, one: &Struct) {
    let (name, data, pointer) = (&one.name, &one.data, pointer(one, out.pointers));
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));

    line(0, &format!("\nimpl{holds} From<{name}{args}> for {pointer} {{"));
    line(1, &format!("fn from(object: {name}{args}) -> Self {{"));
    line(2, "object.0");
    line(1, "}");
    line(0, "}\n");

    // A class that writes itself does so with a method, which needs a pointer.
    if out.pointers == Pointers::Spelled && one.is_shown && !one.abilities.says_repr {
        let data = Struct { name: data.clone(), is_shared: false, ..one.clone() };
        shown(out, &data, false, false, false);
    }
}

/// The pointer to an object as a place, where what stands in the object can have names.
pub fn place(out: &mut Rust, one: &Struct) {
    let (name, data) = (&one.name, &one.data);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let is_spelled = out.pointers == Pointers::Spelled;
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    line(0, &format!("\nimpl{holds} carnelian_std::own::At<{data}{args}> for {name}{args} {{"));

    let (guards, inside) = match is_spelled {
        true => (["std::cell::Ref", "std::cell::RefMut"], "&*self.0"),
        false => (["carnelian_std::own::Looking", "carnelian_std::own::Changing"], "&self.0"),
    };
    for (way, guard) in ["borrow", "borrow_mut"].into_iter().zip(guards) {
        line(1, &format!("fn {way}(&self) -> {guard}<'_, {data}{args}> {{"));
        line(2, &format!("carnelian_std::own::At::{way}({inside})"));
        line(1, "}\n");
    }

    line(1, "fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {");
    line(2, "self.0.trail()");
    line(1, "}");
    line(0, "}\n");
}

/// Write the fields through the implementation derived on the data.
fn serialize(out: &mut Rust, one: &Struct) {
    let (name, data) = (&one.name, &one.data);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let text = format!(
        "impl{holds} serde::Serialize for {name}{args} where {data}{args}: serde::Serialize {{
    /// Write the data behind this handle.
    fn serialize<__S: serde::Serializer>(&self, out: __S) -> Result<__S::Ok, __S::Error> {{
        self.0.borrow().serialize(out)
    }}
}}\n"
    );
    out.line(0, &text, Some(one.span));
}

/// Read a new object and put it behind its own handle.
fn deserialize(out: &mut Rust, one: &Struct) {
    let (name, data) = (&one.name, &one.data);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let params = match holds.strip_prefix('<') {
        Some(rest) => format!("<'de, {rest}"),
        None => "<'de>".to_owned(),
    };

    let text = format!(
        "impl{params} serde::Deserialize<'de> for {name}{args} where {data}{args}: serde::Deserialize<'de> {{
    /// Give each record its own handle.
    fn deserialize<__D: serde::Deserializer<'de>>(input: __D) -> Result<Self, __D::Error> {{
        {data}::deserialize(input).map(Self::from)
    }}
}}\n"
    );
    out.line(0, &text, Some(one.span));
}

/// The handle accepts the same commands as the data.
fn parser(out: &mut Rust, one: &Struct) {
    let (name, data) = (&one.name, &one.data);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let head = format!("for {name}{args} where {data}{args}: clap::Parser");
    let text = format!(
        "impl{holds} clap::Parser {head} {{}}

impl{holds} clap::CommandFactory {head} {{
    /// The command described by the data.
    fn command() -> clap::Command {{ <{data}{args}>::command() }}
    /// The command that updates the data.
    fn command_for_update() -> clap::Command {{ <{data}{args}>::command_for_update() }}
}}

impl{holds} clap::FromArgMatches {head} {{
    /// Wrap the parsed arguments.
    fn from_arg_matches(args: &clap::ArgMatches) -> Result<Self, clap::Error> {{
        <{data}{args}>::from_arg_matches(args).map(Self::from)
    }}

    /// Apply the arguments to the shared data.
    fn update_from_arg_matches(&mut self, args: &clap::ArgMatches) -> Result<(), clap::Error> {{
        self.0.borrow_mut().update_from_arg_matches(args)
    }}
}}\n"
    );
    out.line(0, &text, Some(one.span));
}
