//! The trait of a class for all of its kinds, and the handle that may lead to any of them.

use crate::backend::rust::declarations::classes::family::answers::{
    compared_at, copied, equality, recorded,
};
use crate::backend::rust::declarations::classes::family::HANDLE;
use crate::backend::rust::declarations::functions::head;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Family, Function, Struct};

/// Writes what every kind of a class can do, and the handle that asks an object for it.
pub fn open(out: &mut Rust, one: &Struct, copies_deeply: bool) {
    let Some(family) = one.families.first().filter(|_| one.is_open) else { return };
    contract(out, one, family, copies_deeply);
    asks(out, one, family);
    conversions(out, one, family);
    recorded(out, one, family);
    equality(out, one, family);
    compared_at(out, one, family);
    if copies_deeply {
        copied(out, one, family);
    }
}

/// The trait that the cell of each kind has. The class at the top asks for what goes on without a name.
fn contract(out: &mut Rust, one: &Struct, family: &Family, copies_deeply: bool) {
    let origin = Some(one.span);
    let (kind, handle, data) = (&family.kind, &family.handle, &family.data);
    let above = one.families.get(1).map(|above| format!("{} + ", above.kind));
    let above = above.unwrap_or_default();

    out.line(
        0,
        &format!("\n/// What the object of every kind of `{}` can do.", one.written),
        origin,
    );
    out.line(0, "#[doc(hidden)]\n#[allow(private_interfaces)]", origin);
    let word = if one.public { "pub " } else { "pub(crate) " };
    let within = format!("carnelian_std::own::kin::Within<{data}>");
    let crosses = if family.crosses { " + crn::Crosses" } else { "" };
    out.line(0, &format!("{word}trait {kind}: {above}{within}{crosses} {{"), origin);

    if family.is_top {
        at_top(out, one, family, copies_deeply);
    }

    if !family.links.is_empty() {
        let head = format!("fn __crn_links_{}(self: std::rc::Rc<Self>", one.families.len());
        out.line(1, &format!("{head}, out: &mut Vec<{handle}>);"), origin);
    }
    for method in &family.methods {
        if method.function.has_upper {
            out.line(1, "#[allow(non_snake_case)]", Some(method.function.span));
        }
        out.line(1, &format!("{};", asked(&method.function)), Some(method.function.span));
    }
    out.line(0, "}\n", origin);

    if family.crosses {
        let safety = "// SAFETY: the trait asks for `Crosses`, so that no kind has anything that stays on one thread.";
        let content =
            format!("unsafe impl crn::Content for dyn {kind} {{ type Inner = {data}; }}\n");
        out.line(0, &format!("{safety}\n{content}"), origin);
    }
    let ty = format!("crn::Kin<dyn {kind}, {data}>");
    out.line(0, &format!("{word}type {handle} = {ty};\n"), origin);
}

/// What the compiler asks every object for, whatever its class.
fn at_top(out: &mut Rust, one: &Struct, family: &Family, copies_deeply: bool) {
    let (origin, handle) = (Some(one.span), &family.handle);
    out.line(1, "fn __crn_give(self: std::rc::Rc<Self>, into: &mut dyn std::any::Any);", origin);

    out.line(
        1,
        &format!("fn __crn_same(self: std::rc::Rc<Self>, other: &{handle}) -> bool;"),
        origin,
    );
    let first = format!("fn __crn_is_above(&self, other: &{handle}) -> bool;");
    out.line(1, &first, origin);
    out.line(1, "fn __crn_write(self: std::rc::Rc<Self>, out: &mut String);", origin);
    out.line(1, "#[allow(dead_code)]\nfn __crn_name(&self) -> &'static str;", origin);

    if one.record.to_json {
        let line = "fn __crn_json(self: std::rc::Rc<Self>, out: &mut carnelian_std::JsonWriter);";
        out.line(1, line, origin);
    }

    if one.record.to_csv {
        let head = "fn __crn_csv(self: std::rc::Rc<Self>, columns: &[&str], out";
        out.line(1, &format!("{head}: &mut carnelian_std::CsvWriter);"), origin);
    }
    if copies_deeply {
        let copies = "copies: &mut carnelian_std::Copies";
        let line = format!("fn __crn_apart(self: std::rc::Rc<Self>, {copies}) -> {handle};");
        out.line(1, &line, origin);
    }
}

/// The head of a method of the trait. It takes the pointer, as the object may go on living in what it gives.
pub(super) fn asked(method: &Function) -> String {
    let mut one = method.clone();
    one.public = false;
    one.receiver = Some("self: std::rc::Rc<Self>");
    if !one.is_async {
        return head(&one);
    }

    // A trait has no `async` functions behind a pointer, but functions that give what can be awaited.
    one.is_async = false;
    one.generics = "<'a>".to_owned();
    one.params.iter_mut().for_each(|param| param.ty = param.ty.replace('&', "&'a "));
    let gives = one.gives.take().unwrap_or_else(|| "()".to_owned());
    let future = format!("dyn std::future::Future<Output = {gives}> + 'a");
    one.gives = Some(format!("std::pin::Pin<Box<{future}>>"));
    head(&one)
}

/// The methods of the handle, each of which asks the object. Those of the traits of the program are for these.
fn asks(out: &mut Rust, one: &Struct, family: &Family) {
    let origin = Some(one.span);
    let all: Vec<_> = one.families.iter().flat_map(|one| &one.methods).collect();
    let own: Vec<_> = all.iter().filter(|one| one.of.is_none()).collect();

    if !own.is_empty() {
        out.line(0, &format!("impl {} {{", family.handle), origin);
        own.iter().for_each(|method| ask(out, &method.function));
        out.line(0, "}\n", origin);
    }

    for (of, methods) in &one.abilities.contracts {
        let path = of.strip_prefix("::").unwrap_or(of);
        out.line(0, &format!("impl {path} for {} {{", family.handle), origin);
        methods.iter().for_each(|method| ask(out, method));
        out.line(0, "}\n", origin);
    }
}

/// One method of the handle.
fn ask(out: &mut Rust, method: &Function) {
    let origin = Some(method.span);
    let names: Vec<&str> = method.params.iter().map(|param| param.name.as_str()).collect();
    let wait = if method.is_async { ".await" } else { "" };

    out.line(1, "#[allow(dead_code)]", origin);
    if method.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(method)), origin);
    out.line(
        2,
        &format!("self.__crn_counted().{}({}){wait}", method.name, names.join(", ")),
        origin,
    );
    out.line(1, "}", origin);
}

/// How the handle comes from data and leads to that of another class, and how the object is shown.
fn conversions(out: &mut Rust, one: &Struct, family: &Family) {
    let (handle, data) = (&family.handle, &family.data);
    let text = format!(
        "\
#[allow(dead_code)]
impl {handle} {{
    /// The same object by the handle `T`, if it is of that class.
    pub fn __crn_kind<T: 'static>(&self) -> Option<T> {{
        let mut found: Option<T> = None;
        self.__crn_counted().__crn_give(&mut found);
        found
    }}

    /// Whether the object is of the class that has the handle `T`.
    pub fn __crn_is<T: 'static>(&self) -> bool {{ self.__crn_kind::<T>().is_some() }}

    /// The handle that a thing is reached by, unless it stands right in something else.
    pub fn __crn_at(one: &dyn carnelian_std::own::At<{data}>) -> Option<&Self> {{
        one.whole()?.downcast_ref()
    }}

    /// The object as one of its very class, or what it is instead. No other handle is left by this.
    pub fn __crn_exact(self) -> Result<{exact}, &'static str> {{
        let name = self.__crn_counted().__crn_name();
        self.__crn_taken().ok_or(name)
    }}

    /// The same handle as a `T`, which is the only one if this was.
    pub fn __crn_taken<T: 'static>(self) -> Option<T> {{
        let mut found: Option<T> = None;
        {HANDLE}::into_counted(self.0).__crn_give(&mut found);
        found
    }}
}}

impl From<{data}> for {handle} {{
    /// Gives the data its first handle.
    fn from(data: {data}) -> Self {{ {exact}::from(data).into() }}
}}

impl crn::Repr for {handle} {{
    fn write(&self, out: &mut String) {{ self.__crn_counted().__crn_write(out); }}
}}
",
        exact = one.exact,
    );

    out.line(0, &text, Some(one.span));
}
