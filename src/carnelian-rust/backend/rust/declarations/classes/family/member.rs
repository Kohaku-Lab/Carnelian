//! How one class is a kind of those above it, and of itself.

use crate::backend::rust::declarations::classes::family::open::asked;
use crate::backend::rust::declarations::classes::family::HANDLE;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Asked, Family, Function, Struct};

/// Writes for each class that this one is a kind of that its cell is one of that, too.
pub fn member(out: &mut Rust, one: &Struct, copies_deeply: bool) {
    let cell = format!("crn::Slot{}<{}>", if one.owns_parts { "Own" } else { "" }, one.data);
    for (at, family) in one.families.iter().enumerate() {
        if !family.path.is_empty() {
            within(out, one, family, &cell);
        }
        converted(out, one, family);
        kind(out, one, family, &cell, copies_deeply);
        links(out, one, family, one.families.len() - at);
        out.line(0, "}\n", Some(one.span));
    }
}

/// Where the part of the class above is in the object.
fn within(out: &mut Rust, one: &Struct, family: &Family, cell: &str) {
    let (data, of, path) = (&family.data, &one.data, &family.path);
    let text = format!(
        "\
impl carnelian_std::own::kin::Within<{data}> for {cell} {{
    fn look(&self) -> Result<std::cell::Ref<'_, {data}>, std::cell::BorrowError> {{
        let all = carnelian_std::own::kin::Within::<{of}>::look(self);
        all.map(|all| std::cell::Ref::map(all, |all| &all.{path}))
    }}

    fn change(&self) -> Result<std::cell::RefMut<'_, {data}>, std::cell::BorrowMutError> {{
        let all = carnelian_std::own::kin::Within::<{of}>::change(self);
        all.map(|all| std::cell::RefMut::map(all, |all| &mut all.{path}))
    }}

    fn way(&self) -> Option<carnelian_std::own::Trail<'_>> {{
        carnelian_std::own::kin::Within::<{of}>::way(self)
    }}
}}
"
    );
    out.line(0, &text, Some(one.span));
}

/// The handle for the class above, which leads to the same object.
fn converted(out: &mut Rust, one: &Struct, family: &Family) {
    let mut from = |handle: &str, pointer: &str| {
        let text = format!(
            "\
impl From<{handle}> for {} {{
    /// Another handle to the same object.
    fn from(one: {handle}) -> Self {{ Self::__crn_of({pointer}) }}
}}
",
            family.handle
        );
        out.line(0, &text, Some(one.span));
    };

    from(&one.exact, &format!("{HANDLE}::counted(&one.0)"));
    if one.is_open && !family.path.is_empty() {
        from(&one.name, "one.__crn_counted()");
    }
}

/// What the class above asks of each of its kinds.
fn kind(out: &mut Rust, one: &Struct, family: &Family, cell: &str, copies_deeply: bool) {
    let origin = Some(one.span);
    out.line(0, "#[allow(private_interfaces)]", origin);
    out.line(0, &format!("impl {} for {cell} {{", family.kind), origin);
    let me =
        format!("crn::{}({HANDLE}::wrap(self))", crate::backend::rust::helpers::handle_name(one));

    if family.is_top {
        itself(out, one, family, &me, copies_deeply);
    }
    for method in &family.methods {
        answers(out, one, method, &me);
    }
}

/// What goes on without a name in the program: type questions, comparison, text and copies.
fn itself(out: &mut Rust, one: &Struct, family: &Family, me: &str, copies_deeply: bool) {
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    let mut handles = vec![(one.exact.as_str(), me.to_owned())];
    for of in &one.families {
        handles.push((of.handle.as_str(), format!("{}::__crn_of(self)", of.handle)));
    }

    line(1, "fn __crn_give(self: std::rc::Rc<Self>, into: &mut dyn std::any::Any) {");
    for (at, (handle, value)) in handles.iter().enumerate() {
        let or = if at > 0 { "} else " } else { "" };
        line(2, &format!("{or}if let Some(into) = into.downcast_mut::<Option<{handle}>>() {{"));
        line(3, &format!("*into = Some({value});"));
    }
    line(2, "}");
    line(1, "}\n");

    same(&mut line, one, family, me);
    let other = if one.is_open { "other" } else { "_" };
    let handle = &family.handle;
    line(1, &format!("fn __crn_is_above(&self, {other}: &{handle}) -> bool {{"));
    match one.is_open {
        true => line(
            2,
            &format!("other.__crn_is::<{}>() && !other.__crn_is::<{}>()", one.name, one.exact),
        ),
        false => line(2, "false"),
    }
    line(1, "}\n");

    let text = if one.is_shown { "out" } else { "_" };
    line(1, &format!("fn __crn_write(self: std::rc::Rc<Self>, {text}: &mut String) {{"));
    match one.is_shown {
        true => line(2, &format!("crn::Repr::write(&{me}, out);")),
        false => line(2, "unreachable!(\"nobody shows these\")"),
    }
    line(1, "}\n");

    line(1, "fn __crn_name(&self) -> &'static str {");
    line(2, &format!("{:?}", one.written));
    line(1, "}\n");
    recorded(&mut line, one, family, me);
    if copies_deeply {
        let copies = "copies: &mut carnelian_std::Copies";
        let handle = &family.handle;
        line(1, &format!("fn __crn_apart(self: std::rc::Rc<Self>, {copies}) -> {handle} {{"));
        line(2, &format!("carnelian_std::Apart::apart_in(&{me}, copies).into()"));
        line(1, "}\n");
    }
}

/// What the object itself says to whether another one is equal to it: its `__eq__`, or that one's class and fields.
fn same(line: &mut impl FnMut(usize, &str), one: &Struct, family: &Family, me: &str) {
    let says = one.abilities.says_equal;
    let other = if says || one.auto_eq { "other" } else { "_" };
    let head = format!("fn __crn_same(self: std::rc::Rc<Self>, {other}: &{})", family.handle);
    line(1, &format!("{head} -> bool {{"));

    let exact = &one.exact;
    if says {
        let above = one.abilities.compared_as.iter().find(|(name, _)| *name == "equals");
        let takes = above.map_or(&one.name, |(_, handle)| handle);
        let asked = format!("{me}.equals(&other)");
        line(2, &format!("other.__crn_kind::<{takes}>().is_some_and(|other| {asked})"));
    } else if one.auto_eq {
        line(2, &format!("other.__crn_kind::<{exact}>().is_some_and(|other| {me} == other)"));
    } else {
        line(2, "unreachable!(\"nobody compares these\")");
    }
    line(1, "}\n");
}

/// How the object is written as JSON and as a row, and what of it leads to more of its family.
fn recorded(line: &mut impl FnMut(usize, &str), one: &Struct, family: &Family, me: &str) {
    let exact = &one.exact;
    if family.to_json {
        let name = if one.record.to_json { "out" } else { "_" };
        let head = "fn __crn_json(self: std::rc::Rc<Self>";
        line(1, &format!("{head}, {name}: &mut carnelian_std::JsonWriter) {{"));
        match one.record.to_json {
            true => line(2, &format!("carnelian_std::ToJson::to_json(&{me}, out);")),
            false => line(2, "unreachable!(\"nobody writes these\")"),
        }
        line(1, "}\n");
    }

    if family.to_csv {
        let said = format!("{} has fields outside the columns of this table", one.written);
        let [columns, name] = if one.record.to_csv { ["columns", "out"] } else { ["_", "_"] };
        let head = format!("fn __crn_csv(self: std::rc::Rc<Self>, {columns}: &[&str], {name}");
        line(1, &format!("{head}: &mut carnelian_std::CsvWriter) {{"));

        if one.record.to_csv {
            line(2, &format!("if <{exact} as carnelian_std::ToCsv>::HEADER != columns {{"));
            line(3, &format!("panic!({said:?});"));
            line(2, "}");
            line(2, &format!("carnelian_std::ToCsv::to_csv(&{me}, out);"));
        } else {
            line(2, &format!("panic!({said:?})"));
        }
        line(1, "}\n");
    }
}

/// What of the object leads to more of its family, once nobody else has it.
fn links(out: &mut Rust, one: &Struct, family: &Family, level: usize) {
    if family.links.is_empty() {
        return;
    }
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    let take = if one.owns_parts { "crn::own::alone" } else { "crn::alone" };
    let head = format!("fn __crn_links_{level}(self: std::rc::Rc<Self>, out");
    line(1, &format!("{head}: &mut Vec<{}>) {{", family.handle));
    line(2, &format!("if let Some(mut data) = {take}({HANDLE}::wrap(self)) {{"));

    let way = if family.path.is_empty() { String::new() } else { format!("{}.", family.path) };
    for field in &family.links {
        line(3, &format!("out.extend(data.{way}{field}.take());"));
    }
    line(2, "}");
    line(1, "}\n");
}

/// One method, as this very class has it.
fn answers(out: &mut Rust, one: &Struct, method: &Asked, me: &str) {
    let function = &method.function;
    let origin = Some(function.span);
    let names: Vec<&str> = function.params.iter().map(|param| param.name.as_str()).collect();

    if let Some(in_class) = &method.in_class {
        let call = format!("{}::{in_class}", one.name);
        let call = as_asked(one, function, call);
        let call =
            if function.is_async { format!("Box::pin(async move {{ {call} }})") } else { call };
        out.line(1, &format!("{} {{", asked(function)), origin);
        out.line(2, &call, origin);
        return out.line(1, "}\n", origin);
    }

    let call = match &method.of {
        Some(of) => {
            let of = of.strip_prefix("::").unwrap_or(of);
            let args: Vec<_> = std::iter::once("&me").chain(names).collect();
            format!("<{} as {of}>::{}({})", one.exact, function.name, args.join(", "))
        }
        None => format!("me.{}({})", function.name, names.join(", ")),
    };

    if function.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", asked(function)), origin);
    if function.is_async {
        out.line(2, &format!("Box::pin(async move {{ let me = {me}; {call}.await }})"), origin);
    } else {
        out.line(2, &format!("let me = {me};"), origin);
        out.line(2, &call, origin);
    }
    out.line(1, "}\n", origin);
}

/// What a method of the class gives, as the class above says it. It may give an object of its own class.
fn as_asked(one: &Struct, function: &Function, call: String) -> String {
    let call = if function.is_async { format!("{call}.await") } else { call };
    let gives = function.gives.as_deref().unwrap_or_default();
    let is_handle = |ty: &str| one.families.iter().any(|family| family.handle == ty);

    let (inner, is_result) =
        match gives.strip_prefix("Result<").and_then(|all| all.rsplit_once(", ")) {
            Some((inner, _)) => (inner, true),
            None => (gives, false),
        };
    let inside = inner.strip_prefix("Option<").and_then(|all| all.strip_suffix('>'));
    let change = match inside {
        Some(inside) if is_handle(inside) => "|one| one.map(Into::into)",
        None if is_handle(inner) => "Into::into",
        _ => return call,
    };

    match (is_result, inside) {
        (true, _) => format!("{call}.map({change})"),
        (false, Some(_)) => format!("{call}.map(Into::into)"),
        (false, None) => format!("{call}.into()"),
    }
}
