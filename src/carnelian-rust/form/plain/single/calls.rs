//! Calls of the functions of the program.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{may_move, From, Home, Uses, Want};
use crate::layout;
use crate::steps::{Does, Line, Slot, Step};
use crate::types::rust::module_path;
use crate::types::Type;

impl Plain<'_> {
    /// A call as it is written, with what comes of it. One that may fail gives a `Result`.
    pub fn made(&mut self, line: &Line) -> Expr {
        let (into, does, args) = match &line.step {
            crate::steps::Step::Call { into, does, args }
            | crate::steps::Step::Try { into, does, args, .. } => (*into, does, args),
            _ => return self.no_rust("this step as a call"),
        };

        let fills = Uses::of(self.body, &line.step).fills;
        let from = fills.into_iter().find(|(slot, _)| Some(*slot) == into);
        self.comes = from.map_or(From::New, |(_, from)| from);

        if let Some(name) = self.jobs.joined.remove(&line.number) {
            return Expr::Name(name);
        }
        let made = self.call(line, does, args, into);
        match does {
            Does::Await(_) => made.awaited(),
            _ => made,
        }
    }

    /// What one thing that is done looks like.
    fn call(&mut self, line: &Line, does: &Does, args: &[Slot], into: Option<Slot>) -> Expr {
        match does.itself() {
            Does::Function { name, types, open, .. } => {
                let args = self.arguments(line, args, open, 0);
                let function = self.function(name, types, into);
                Expr::Call { function, args }
            }

            Does::Method { .. } => self.method(line, does.itself(), args),

            Does::Static { class, class_types, name, types, open, .. } => {
                let args = self.arguments(line, args, open, 0);
                let class = self.owner(class) + &in_brackets(class_types);
                let name = layout::method_name(name);
                Expr::Call { function: format!("{class}::{name}{}", in_brackets(types)), args }
            }
            Does::New { class, .. } => {
                let args = (0..args.len()).map(|at| self.given(line, at)).collect();
                self.new_object(class, args, into)
            }

            Does::Value => {
                let function = Box::new(self.name(args[0]));
                let args = (1..args.len()).map(|at| self.given(line, at)).collect();
                Expr::Invoke { function, args }
            }
            Does::Crate(call) => self.of_crate(line, call, args),
            Does::Next { item, fails } => self.next(line, args, item.as_deref(), *fails),
            Does::Iterate(action) => self.iteration(line, args, *action, into),

            Does::HandsOver | Does::Holds | Does::LetGo | Does::Looks(_) => {
                self.handed(line, does.itself(), args[0], into)
            }

            does => match crate::homes::operation(self.body, does, args, into) {
                Some(contract) if !contract.rust.is_empty() => {
                    self.note_operation(&contract, does, args, into);
                    if let Some(found) = self.looked_for(does, args) {
                        return found;
                    }
                    self.filled(&contract, line, (does, args), into)
                }
                _ => self.no_rust(&format!("{does:?}")),
            },
        }
    }

    /// A method of an object. What stands right in something else has no pointer that could have methods, so
    /// that the function with the data is called.
    fn method(&mut self, line: &Line, does: &Does, args: &[Slot]) -> Expr {
        let Does::Method { class, name, types, open, .. } = does else {
            return self.no_rust("this method");
        };

        let borrowed = self.body.slots[args[0]].ty == Type::Str
            && self.program.added.iter().any(|one| {
                one.key == *class
                    && one.methods.iter().any(|method| method.name == *name)
                    && crate::form::declarations::on_str(one)
            });

        let name = layout::method_name(name);
        if self.is_in_enum(args[0]) || self.stands(args[0]) {
            let me = self.place_of(args[0]);
            let args = self.arguments(line, args, open, 1);
            let function = format!("{}::{name}", layout::data_of(self.program, class));
            return Expr::Call { function, args: std::iter::once(me).chain(args).collect() };
        }

        if borrowed {
            let me = self.looked_at(args[0]);
            let args = self.arguments(line, args, open, 1);
            let extension = crate::check::methods_name(class);
            let function = format!("<str as {extension}>::{name}{}", in_brackets(types));
            return Expr::Call { function, args: std::iter::once(me).chain(args).collect() };
        }

        let of = self.receiver(line, args[0]);
        let args = self.arguments(line, args, open, 1);
        of.method(&(name + &in_brackets(types)), args)
    }

    /// Whether a slot has a class's object that may stand right in something else.
    pub(super) fn stands(&self, slot: Slot) -> bool {
        let is_part = self.homes.kinds[slot] == Home::Item || self.homes.guests[slot];
        (is_part || self.anywhere[slot]) && matches!(self.body.slots[slot].ty, Type::Class(..))
    }

    /// A thing that goes from one who has it to another, or that is lent.
    fn handed(&mut self, line: &Line, does: &Does, of: Slot, into: Option<Slot>) -> Expr {
        match does {
            // A thing that somebody has alone from now on, or that everybody has from now on.
            Does::HandsOver => self.given(line, 0),
            Does::Holds if !matches!(self.homes.kinds[of], Home::View(_) | Home::Change(_)) => {
                let given = self.given(line, 0);
                let ty = &self.body.slots[of].ty;

                if matches!(ty, Type::Maybe(_))
                    && into.is_some_and(|i| self.homes.kinds[i] == Home::Shared)
                {
                    return self.shared_option(ty, given);
                }
                self.held_by_all(ty, given)
            }

            // The borrow that the function got is all that is needed.
            Does::Holds if into.is_some_and(|into| self.homes.kinds[into] != Home::Item) => {
                self.name(of)
            }

            Does::Holds => {
                let is_changed = matches!(self.homes.kinds[of], Home::Change(_));
                let name = if is_changed { "LentMut" } else { "Lent" };
                Expr::call(&format!("carnelian_std::own::{name}::new"), self.name(of))
            }
            Does::LetGo => Expr::Unit,
            Does::Looks(true) => self.changed(of),
            Does::Looks(false) => self.looked_at(of),
            _ => self.no_rust("this way to hand something over"),
        }
    }

    /// A tuple whose parts came by themselves, with each of them for everybody to share.
    fn held_by_all(&self, ty: &Type, value: Expr) -> Expr {
        let Type::Tuple(parts) = ty else { return value };
        let part = |(at, ty): (usize, &Type)| {
            let part = Expr::Field { of: Box::new(value.clone()), name: at.to_string() };
            match ty {
                Type::Own(inner) => self.shared_option(inner, part),
                Type::Tuple(_) => self.held_by_all(ty, part),
                _ => part,
            }
        };
        Expr::Tuple(parts.iter().enumerate().map(part).collect())
    }

    /// The arguments behind the first `from`. A type that is open gets even small values by reference.
    fn arguments(&mut self, line: &Line, args: &[Slot], open: &[usize], from: usize) -> Vec<Expr> {
        let args = args.iter().enumerate().skip(from);

        let args = args.map(|(at, slot)| {
            let ty = &self.body.slots[*slot].ty;
            if self.may_move(line, at, *slot) {
                return Expr::BorrowMut(Box::new(self.moving(*slot, "anything", vec![]).deref()));
            }

            match (open.contains(&(at - from)), ty) {
                (true, Type::Class(..)) if crate::homes::is_object(ty) => self.open_class(line, at),

                (true, ty) if ty.is_plain() => self.name(*slot).borrow(),
                // What is open stands for a whole text, and not for its characters.
                (true, Type::Str | Type::Bytes) => match self.homes.kinds[*slot] {
                    Home::View(_) => self.another(*slot).borrow(),
                    _ => self.name(*slot).borrow(),
                },

                _ => self.given(line, at),
            }
        });
        args.collect()
    }

    /// Whether the callee is only lent an argument and may move what somebody has a name for.
    fn may_move(&self, line: &Line, at: usize, slot: Slot) -> bool {
        let (Step::Call { does, .. } | Step::Try { does, .. }) = &line.step else { return false };
        let ty = &self.body.slots[slot].ty;
        self.is_behind(slot)
            && does.views().contains(&at)
            && does.name().is_some_and(|name| may_move(self.program, self.reach, &name, at, ty))
    }

    /// A generic function borrows the handle that implements its Rust trait.
    fn open_class(&mut self, line: &Line, at: usize) -> Expr {
        let want = Uses::of(self.body, &line.step).wants[at].1;
        let value = self.given_as(line, at, want);
        if want != Want::Use(crate::contracts::Use::Keep) {
            return value;
        }

        // A moved handle becomes a temporary that can be borrowed mutably.
        let value = match self.homes.held[line.number][at].1 {
            crate::homes::Held::Move => Expr::block(vec![], value),
            _ => value,
        };
        Expr::BorrowMut(Box::new(value))
    }

    /// The object that a method belongs to.
    fn receiver(&mut self, line: &Line, of: Slot) -> Expr {
        if self.body.slots[of].ty == Type::Str && matches!(self.homes.kinds[of], Home::View(_)) {
            self.note_kept(of);
            return self.inside(of).to_text();
        }
        match Uses::of(self.body, &line.step).wants[0].1 {
            Want::Pointer => self.name(of),
            Want::Use(crate::contracts::Use::Change) => self.inside_changed(of),
            _ => self.inside(of),
        }
    }

    /// An object of a class without an `__init__` of its own.
    fn new_object(&mut self, class: &str, args: Vec<Expr>, into: Option<Slot>) -> Expr {
        let mut all = self.program.classes.iter().chain(&self.program.others);
        let Some(one) = all.find(|one| one.name.path == class) else {
            let function = format!("{}::new", layout::type_name(class));
            return Expr::Call { function, args };
        };

        if crate::types::is_of_project(class) {
            let names = one.fields.iter().map(|field| layout::field_name(&field.name));
            let fields = names.zip(args).collect();
            return Expr::Record { name: layout::data_name(&one.name), fields };
        }

        // It gets its first pointer right here where it needs one.
        let is_shared = into.is_some_and(|into| self.homes.kinds[into] == Home::Shared);
        let name = match is_shared && !one.name.is_error && crate::program::is_public(&one.name) {
            true => {
                self.comes = From::Anyone;
                layout::handle_name(&one.name)
            }
            false => layout::data_name(&one.name),
        };
        let make = if one.ordered_fields() { "__from_fields" } else { "new" };
        Expr::Call { function: format!("{name}::{make}"), args }
    }

    /// The name of a function or a constructor.
    fn function(&self, name: &str, types: &[Type], into: Option<Slot>) -> String {
        let types = in_brackets(types);
        if into.is_some_and(|i| self.jobs.threaded.contains(&i)) {
            if let Some(threaded) = self.program.producers.get(name) {
                return format!("{}{types}", layout::name(threaded));
            }
        }

        if let Some(class) = name.strip_suffix("::new") {
            if let Some(slot) = into.filter(|&slot| self.homes.kinds[slot] == Home::Own) {
                if let Type::Class(name, _) = &self.body.slots[slot].ty {
                    return format!("{}{types}::new", layout::data_name(name));
                }
            }
            return format!("{}{types}::new", self.owner(class));
        }

        match name.rsplit_once("::") {
            Some((file, name)) => format!("{}::{}{types}", module_path(file), layout::name(name)),
            None => format!("{}{types}", layout::name(name)),
        }
    }

    /// The type whose name stands before that of a method.
    fn owner(&self, class: &str) -> String {
        layout::owner_name(self.program, class)
    }
}

/// `::<A, B>`, or nothing.
fn in_brackets(types: &[Type]) -> String {
    if types.is_empty() {
        return String::new();
    }
    let types: Vec<String> = types.iter().map(layout::stored).collect();
    format!("::<{}>", types.join(", "))
}
