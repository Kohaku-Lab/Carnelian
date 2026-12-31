//! How a call takes what can stand right inside of something else, and gives it back.

use crate::backend::python::functions::free;
use crate::form::rust::{OnPlace, Placing, PyFunction, PyParam, Way};
use crate::program::{Mode, Param};
use crate::types::Type;

/// What stands before a call for the arguments that are borrowed where they stand, and the calls around it.
pub fn placed(one: &PyFunction, before: &mut Vec<String>) {
    for param in &one.params {
        let Way::Placed(how) = param.way else { continue };
        let name = &param.name;
        match how {
            Placing::Take | Placing::Keep => {}
            _ if is_lent(param) => {}
            _ if matches!(param.ty, Type::Class(..)) => {
                before.push(format!("let {name} = crn::placed({name})?;"));
            }
            _ => before.push(format!("let {name} = crn::standing({name}.own())?;")),
        }
    }
}

/// Whether a list of Python will do for a parameter, whose items are copies that stay the same.
fn is_lent(param: &PyParam) -> bool {
    let only_looks = matches!(param.way, Way::Placed(Placing::Look | Placing::Anywhere));
    let has_objects =
        |item: &Type| matches!(item, Type::Own(one) if matches!(**one, Type::Class(..)));
    only_looks && matches!(&param.ty, Type::List(item) if has_objects(item))
}

/// The lines that ask for everything that goes, and then take it. With `stays`, what it came from is kept.
pub fn taken(params: &[PyParam], (py, hands): (&str, &str), to: &str, stays: bool) -> Vec<String> {
    let all: Vec<_> =
        params.iter().filter(|param| param.way.takes()).map(|param| &param.name).collect();
    if all.is_empty() {
        return Vec::new();
    }

    let mut lines = vec![format!("let mut {hands} = carnelian_std::own::handed::Hands::new();")];
    let asks = all.iter().map(|name| format!("let {name} = {name}.ask({py}, &mut {hands})?;"));
    lines.extend(asks);
    lines.extend(all.iter().map(|name| {
        let from = if stays { format!("{name}_from") } else { "_".to_owned() };
        format!("let ({name}, {from}) = {name}.take(&{hands}, {to:?});")
    }));
    lines
}

/// The call as a `PyResult`, inside of those that lend it a list. All that goes is taken in there: a list that is
/// lent stays as it is from before that.
pub fn run(one: &PyFunction, ran: String, before: &mut Vec<String>) -> String {
    let (py, hands) = (free(one, "py"), free(one, "hands"));
    let takes = taken(&one.params, (&py, &hands), &one.name, false);
    let lent: Vec<_> = one.params.iter().filter(|param| is_lent(param)).collect();
    if lent.is_empty() {
        before.extend(takes);
        return ran;
    }

    let mut ran = match takes.is_empty() {
        true => ran,
        false => format!("{{ {} {ran} }}", takes.join(" ")),
    };
    for param in lent {
        let name = &param.name;
        ran = format!("crn::lend({py}, {name}, |{name}| {ran})");
    }
    ran
}

/// The argument in the call itself.
pub fn argument(one: &PyFunction, param: &PyParam, how: Placing) -> String {
    let name = &param.name;
    let place = if is_lent(param) { name.clone() } else { format!("&*{name}") };
    match how {
        Placing::Take => name.clone(),
        Placing::Keep => format!("&carnelian_std::own::python::shared({name})"),

        Placing::Anywhere => place,
        Placing::Look => format!("&*{name}.borrow()"),
        Placing::Change => format!("&mut *{name}.borrow_mut()"),
        Placing::Move => {
            let what = format!("{}()", one.name);
            format!("&mut *carnelian_std::own::moving::anything({place}, {what:?})")
        }
    }
}

/// Whether the function needs the interpreter for this.
pub fn needs_py(one: &PyFunction) -> bool {
    let takes = |param: &PyParam| param.way.takes() || is_lent(param);
    one.params.iter().any(takes) || one.gives.holds_own_parts()
}

/// The object of a method, before the call. `of` is what the object of Python has.
pub fn receiver(how: &OnPlace, me: &str, of: &str) -> String {
    match how {
        OnPlace::Anywhere(_) => format!("let {me} = crn::live(&{of})?.pinned();"),
        OnPlace::Handle(handle) => {
            format!("let {me} = super::crn::{handle}(crn::pointer(&{of})?);")
        }
    }
}

/// What Python gets of a result with things right in it, where `ran` is the call as a `PyResult`.
pub fn result(one: &PyFunction, ran: &str, py: &str) -> Option<String> {
    if !one.gives.holds_own_parts() {
        return None;
    }
    let part = match &one.gives {
        // What may be missing has its pointer inside.
        Type::Maybe(inner) if !one.gives_own => {
            let kind = if matches!(**inner, Type::Dict(..)) { "own_dict" } else { "own_list" };
            let given = format!("|one| crn::{kind}({py}, one)");
            return Some(format!("{ran}?.map_or_else(|| Ok({py}.None()), {given})"));
        }
        ty => ty,
    };

    Some(match (one.returns_handle, part) {
        (true, Type::Dict(..)) => format!("crn::own_dict({py}, {ran}?)"),
        (true, _) => format!("crn::own_list({py}, {ran}?)"),
        (false, _) => {
            format!("carnelian_std::own::handed::Part::<crn::Here>::alone({ran}?, {py})")
        }
    })
}

/// How an argument of this type comes over, if that is not as any other value.
pub fn placing(one: &Param, facts: Facts) -> Option<Placing> {
    let is_part = |ty: &Type| match ty {
        Type::Class(name, _) => (facts.is_handed)(name.path.as_str()),
        ty => ty.has_own_parts(),
    };
    let takes = one.mode == Mode::Take && matches!(&one.ty, Type::Maybe(ty) if is_part(ty.held()));
    if !takes && !is_part(&one.ty) {
        return None;
    }

    match (one.mode, one.is_view) {
        (Mode::Take, _) => Some(Placing::Take),
        (Mode::Mutable, true) if facts.moves => Some(Placing::Move),
        (Mode::Mutable, true) => Some(Placing::Change),
        (_, true) => Some(Placing::Look),
        _ if facts.is_anywhere => Some(Placing::Anywhere),
        // An object has a pointer then, as it always had.
        _ => one.ty.has_own_parts().then_some(Placing::Keep),
    }
}

/// What is known of a parameter beside its declaration.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub is_handed: &'a dyn Fn(&str) -> bool,
    /// Whether the function only uses it while it runs.
    pub is_anywhere: bool,
    /// Whether it moves what stands in it.
    pub moves: bool,
}
