//! Private forms of methods which read two records in order and only compute with numbers.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::form::rust::{Expr, Function, Module, Param, StmtKind};
use crate::form::tidy::each_value;
use crate::layout;
use crate::program::{self, Program};
use crate::steps::{Body, Does, Link, Make, Step};
use crate::types::Type;

/// The methods in this file that have an equivalent on data, with the ones used marked.
#[derive(Clone, Debug, Default)]
pub struct Readers(Rc<RefCell<BTreeMap<String, Reader>>>);

/// One method on the two records rather than their handles.
#[derive(Debug)]
struct Reader {
    handle: String,
    method: Function,
    used: bool,
}

impl Readers {
    /// Makes the available methods and slice walks known to this body.
    pub fn prepare(&self, plain: &mut crate::form::plain::Plain) {
        plain.sources.readers.clone_from(self);
        if !plain.sources.loops.is_empty() {
            plain.sources.windows(plain.body, plain.homes, plain.reach);
        }
    }

    /// Keeps a straight-line reader once its method body is available.
    pub fn keep(
        &self,
        program: &Program,
        f: &program::Function,
        class: Option<&str>,
        body: &Body,
        made: &Function,
    ) {
        let Some(class) = class else { return };
        if f.contract.is_some() || f.above_of.is_some() || !arithmetic(body) {
            return;
        }

        let Some(record) = program.classes.iter().find(|c| c.name.path == class) else { return };
        if record.is_error
            || record.parent.is_some()
            || program.parents.contains(&record.name.path)
            || !record.generics.is_empty()
            || program.is_rooted(record)
        {
            return;
        }

        let handle = layout::handle_name(&record.name);
        let data = layout::data_name(&record.name);
        let Some(method) = on_data(made, &handle, &data) else { return };
        if record.methods.iter().any(|m| layout::method_name(&m.name) == method.name) {
            return;
        }
        let reader = Reader { handle, method, used: false };
        self.0.borrow_mut().insert(format!("{class}::{}", f.name), reader);
    }

    /// Whether the method only looks at the data.
    pub fn knows(&self, class: &str, name: &str) -> bool {
        self.0.borrow().contains_key(&format!("{class}::{name}"))
    }

    /// The associated function to call with the two open objects.
    pub fn use_pair(&self, class: &str, name: &str) -> Option<String> {
        let mut all = self.0.borrow_mut();
        let reader = all.get_mut(&format!("{class}::{name}"))?;
        reader.used = true;
        Some(format!("{}::{}", reader.handle, reader.method.name))
    }

    /// Gives each handle its private methods used by calls in this file.
    pub fn install(&self, module: &mut Module) {
        for reader in self.0.take().into_values().filter(|r| r.used) {
            if let Some(record) = module.structs.iter_mut().find(|s| s.name == reader.handle) {
                record.methods.push(reader.method);
            }
        }
    }
}

/// Two immediate field reads followed only by numeric expressions.
fn arithmetic(body: &Body) -> bool {
    let [a, b, ..] = body.lines.as_slice() else { return false };
    let field = |step: &Step, i| matches!(step,Step::Name {place,..} if place.root==i && matches!(place.path.as_slice(),[Link::Field(_)]));
    if !field(&a.step, 0) || !field(&b.step, 1) {
        return false;
    }

    let scalar = |slot: usize| matches!(body.slots[slot].ty, Type::Float | Type::Int);
    body.lines.iter().all(|line| match &line.step {
        Step::Name { into, .. } => scalar(*into) && (field(&line.step, 0) || field(&line.step, 1)),
        Step::Make { what: Make::Int(_) | Make::Float(_), .. } => true,
        Step::Call { into: Some(into), does: Does::Compute(_) | Does::As, args } => {
            scalar(*into) && args.iter().all(|i| scalar(*i))
        }
        Step::Leave { with: Some(i), .. } => scalar(*i),
        _ => false,
    })
}

/// The same expression with direct reads of the two parameters.
fn on_data(made: &Function, handle: &str, data: &str) -> Option<Function> {
    let [other] = made.params.as_slice() else { return None };
    if other.ty != format!("&{handle}")
        || made.receiver != Some("&self")
        || made.anywhere.is_some()
        || made.raises
        || made.is_async
        || made.producer.is_some()
        || !made.decorators.is_empty()
        || !made.generics.is_empty()
    {
        return None;
    }

    if made.body.len() != 1
        || !matches!(made.body[0].kind, StmtKind::Last(_) | StmtKind::Return(Some(_)))
    {
        return None;
    }

    let mut method = made.clone();
    let mut seen = [false; 2];
    each_value(&mut method.body, &mut |e| {
        let Expr::Method { on, name, args } = e else { return };
        if name != "borrow" || !args.is_empty() {
            return;
        }
        let Expr::Name(root) = &**on else { return };

        if root == "self" {
            seen[0] = true;
            *e = Expr::name("first");
        } else if root == &other.name {
            seen[1] = true;
            *e = Expr::name("second");
        }
    });

    method.name = format!("__crn_read_{}", made.name.trim_start_matches("r#"));
    method.written.clone_from(&method.name);
    method.public = false;
    method.is_spare = true;
    method.receiver = None;
    method.doc = None;
    method.params = ["first", "second"]
        .map(|name| Param { name: name.into(), ty: format!("&{data}"), mutable: false })
        .into();
    (seen == [true, true]).then_some(method)
}
