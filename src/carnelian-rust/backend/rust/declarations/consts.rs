//! Values that have a name.

use crate::backend::rust::declarations::functions::public;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Const, Expr};
use crate::layout::Initialization;

/// Writes a value that has a name in the whole file.
pub fn constant(out: &mut Rust, one: &Const) {
    let (vis, name, ty) = (public(one.public), &one.name, &one.ty);
    if one.is_made {
        let line = if one.thread_local {
            local_static(one, vis, name)
        } else {
            format!("{vis}{}", lazy_static(one, name))
        };
        out.in_scope(name.trim_start_matches("r#"), |out| out.line(0, &line, Some(one.span)));
    } else {
        let given = value(&one.value, 0);
        out.line(0, &format!("{vis}const {name}: {ty} = {given};"), Some(one.span));
    }
}

/// A constant with pointers in it: one for each thread, or one for all of them where Python has it.
pub fn local_static(one: &Const, vis: &str, name: &str) -> String {
    if !one.for_python {
        return thread_static(one, vis, name);
    }
    let (ty, init) = (&one.ty, value(&one.value, 0));
    let constant = "carnelian_std::shared::python::Constant";
    let of_thread = thread_static(one, vis, name);
    format!(
        "#[cfg(feature = \"python\")]
{vis}static {name}: {constant}<{ty}> = {constant}::new(|| {init});
#[cfg(not(feature = \"python\"))]
{of_thread}"
    )
}

/// A pointer constant lives past thread teardown, which can run without Python's GIL.
fn thread_static(one: &Const, vis: &str, name: &str) -> String {
    let ty = &one.ty;
    let init = value(&one.value, 0).replace('\n', "\n        ");

    let body = match &one.initialization {
        Initialization::Local => init,
        Initialization::Data { ty: data, wrap } => seeded(data, wrap, &init),
        Initialization::Bound => format!(
            r#"{{
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {{
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }}

            {init}
        }}"#
        ),
    };

    format!(
        r#"std::thread_local! {{
    {vis}static {name}: std::mem::ManuallyDrop<{ty}> = {{
        std::mem::ManuallyDrop::new({body})
    }};
}}"#
    )
}

/// One initialization, a data copy for later readers, and one local handle per thread.
fn seeded(data: &str, wrap: &str, init: &str) -> String {
    format!(
        r#"{{
            static SEED: std::sync::OnceLock<{data}> = std::sync::OnceLock::new();
            crn::once_for_all(&SEED, || {init}, |v| (*v.borrow()).clone(), {wrap})
        }}"#
    )
}

/// A shared initializer, using the function directly for a call with no arguments.
pub fn lazy_static(one: &Const, name: &str) -> String {
    let init = match &one.value {
        Expr::Call { function, args } if args.is_empty() => function.clone(),
        other => format!("|| {}", value(other, 0)),
    };
    let lock = "std::sync::LazyLock";
    format!("static {name}: {lock}<{}> = {lock}::new({init});", one.ty)
}
