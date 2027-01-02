//! Where an error goes, and what is known on the way there.

use crate::check::checker::Checker;
use crate::check::flow::State;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{ErrorValue, Exit, ExprKind, Role, VarId};
use crate::source::Span;
use crate::types::builtins::{family, ROOT_ERROR};
use crate::types::{said, Type};

/// A borrowed native value cannot supply an owned value unless it can be copied.
pub fn original_error(ty: &Type, span: Span, payload: bool) -> Option<Diagnostic> {
    let Type::Rust(one) = ty.bare() else { return None };
    if one.is_clone || one.is_copy || one.path == "crn::ParseError" {
        return None;
    }

    if !payload {
        let message = format!("this would copy `{ty}` into `{ty} | None`, but it cannot be copied");
        let wrong = Diagnostic::new(Kind::Type, span, message);
        return Some(wrong.or("give it a value of its own", "item = ..."));
    }
    let message = format!("`{ty}` may be shared; this needs the original error");
    let wrong = Diagnostic::new(Kind::Type, span, message);
    Some(wrong.or("keep the shared error in the first line", "raise Exception"))
}

/// A `try`, while its lines are read.
pub struct Catching {
    pub number: usize,
    /// The errors that one of its `except` is for.
    pub catches: Vec<String>,
    /// Whether one of them is for every error.
    pub catches_all: bool,
    /// An unbound catch-all that does not pass the error on, even as a cause.
    pub ignores_error: bool,
    /// Whether an error at hand comes to it. One in an `except` or the `else` does not.
    pub is_open: bool,
    pub has_finally: bool,

    /// The errors that came, each once.
    pub came: Vec<String>,
    /// Unhandled alternatives of explicit `or raise` calls and their original sites.
    pub passing: Vec<(String, Span)>,
    /// Narrowed types arriving inside an existing carrier.
    pub forwarded: Vec<String>,
    /// The concrete instantiation of each generic crate error reaching this block.
    pub concrete: Vec<(String, crate::types::Type)>,
    /// What is known where one of them is raised.
    pub exits: Vec<State>,
    /// What is known where the program leaves the `try` without its end.
    pub leaving: Vec<State>,

    /// How many variables, loops and things to go through there were before it.
    pub vars: usize,
    pub loops: usize,
}

impl Checker {
    /// The concrete generic Rust payloads of this handler.
    pub fn handler_payloads(&self, errors: &[String]) -> Vec<(String, Type)> {
        self.tries
            .last()
            .into_iter()
            .flat_map(|t| &t.concrete)
            .filter(|(name, _)| errors.contains(name))
            .cloned()
            .collect()
    }

    /// A typed handler of an open error keeps the carrier and a proof of the payload type.
    pub fn shared_payloads(&self, came: &[String], errors: &[String]) -> Vec<(String, Type)> {
        let shared = |name: &String| {
            let open = |base: &String| family(base).is_some() && self.covers(base, name);
            let forwarded = self
                .tries
                .last()
                .is_some_and(|one| one.forwarded.iter().any(|given| self.may_meet(name, given)));
            if family(name).is_some() || !(forwarded || came.iter().any(open)) {
                return None;
            }

            let ty = self.error_type(name)?;
            if matches!(&ty, Type::Rust(one) if one.path == "crn::ParseError") {
                return None;
            }
            let root = Type::Class(self.class_names[ROOT_ERROR].clone(), vec![ty]);
            Some((name.clone(), root))
        };
        errors.iter().filter_map(shared).collect()
    }

    /// A field shared by every concrete error still possible at this point.
    pub fn error_field(&self, of: &Type, name: &str) -> Option<Option<Type>> {
        if matches!(of, Type::Rust(one) if one.path == "crn::ParseError") {
            return Some((name == "message").then_some(Type::Str));
        }
        let types = of.alternatives()?;
        let field = |one: &Type| self.field_type(one, name);
        let first = field(types.first()?);
        Some(first.filter(|ty| types.iter().skip(1).all(|one| field(one).as_ref() == Some(ty))))
    }

    /// The original handle with a proof of the type selected by `except`.
    pub fn borrowed_error(&mut self, name: &crate::syntax::tree::Name, ty: &Type) -> (VarId, bool) {
        let var = self.variable(&name.text, ty.clone(), Role::Item, name.span);
        self.name_var(name, var);
        if let Some(place) = crate::check::flow::canonical_place(&self.local(var, name.span)) {
            let member = ty.alternatives().and_then(|types| types.first()).cloned();
            self.state.known.entry(place).or_default().kind = member;
        }
        (var, false)
    }

    /// Which alternatives can reach their destination still inside the carrier.
    pub fn destination(&mut self, exit: Exit, names: &[String], shared: bool, span: Span) -> bool {
        let target = self.tries.iter_mut().find(|one| Exit::Try(one.number) == exit);
        if let Some(one) = target {
            one.forwarded.extend_from_slice(names);
            return true;
        }

        let mut carries = true;
        for name in names {
            if self.raises.iter().any(|to| family(to).is_some() && self.covers(to, name)) {
                continue;
            }

            carries = false;
            if shared {
                if let Some(ty) = self.error_type(name) {
                    self.found.extend(original_error(&ty, span, true));
                }
            }
        }
        carries
    }

    /// The error and the alternatives it still has when raised, with or without a new cause.
    pub fn sent_error(&mut self, error: &mut ErrorValue, replace: bool, pass: bool) -> Exit {
        let exit = self.raised_exit(error, pass);
        let span = error.value.span;
        let value = &error.value;
        let source = match &value.kind {
            ExprKind::Known(of) if of.ty.error_family().is_some() => Some(of.as_ref()),
            _ if value.ty.alternatives().is_some() => Some(value),
            _ if replace && matches!(value.ty, Type::Rust(_)) => None,
            _ => return exit,
        };

        let members = value.ty.alternatives().unwrap_or(std::slice::from_ref(&value.ty));
        let names: Vec<_> = members.iter().filter_map(|ty| self.exception_name(ty)).collect();
        let shared = source
            .is_some_and(|of| of.ty.alternatives().is_none() || self.caught.iter().any(|c| c.open));
        if self.destination(exit, &names, shared, span) {
            let ty = Type::Class(self.class_names[ROOT_ERROR].clone(), members.to_vec());
            error.value = self.as_any(source.unwrap_or(value).clone(), &ty);
            error.name = ROOT_ERROR.to_owned();
        }
        exit
    }

    /// The destination of a checked error, including a concrete Rust instantiation.
    fn raised_exit(&mut self, error: &ErrorValue, pass: bool) -> Exit {
        let span = error.value.span;
        let ty = &error.value.ty;
        let Some(types) = ty.alternatives() else {
            if matches!(ty, Type::Rust(one) if !one.args.is_empty()) {
                self.reaching_error(error.name.clone(), ty.clone(), span);
            }
            return self.error_exit(std::slice::from_ref(&error.name), span, pass);
        };

        let names: Vec<_> = types.iter().filter_map(|one| self.exception_name(one)).collect();
        for (one, name) in types.iter().zip(&names) {
            if matches!(one, Type::Rust(foreign) if !foreign.args.is_empty()) {
                self.reaching_error(name.clone(), one.clone(), span);
            }
        }
        self.error_exit(&names, span, pass)
    }

    /// Where these errors go that are raised at `span`. When they go to several places, or to a caller
    /// who does not know of them, that is said.
    pub fn exit_for(&mut self, errors: &[String], span: Span) -> Exit {
        self.error_exit(errors, span, false)
    }

    /// Explicit propagation allows a try to handle only part of the result.
    pub fn error_exit(&mut self, errors: &[String], span: Span, pass: bool) -> Exit {
        for at in (0..self.tries.len()).rev().filter(|at| self.tries[*at].is_open) {
            let one = &self.tries[at];
            let may_be = |error: &&String| {
                one.catches_all || one.catches.iter().any(|name| self.may_meet(name, error))
            };
            let caught: Vec<&String> = errors.iter().filter(may_be).collect();
            if caught.is_empty() {
                continue;
            }

            // One that is only for some kinds of an error leaves the others.
            let is_whole = |error: &String| {
                one.catches_all || one.catches.iter().any(|name| self.covers(name, error))
            };
            let rest: Vec<_> = errors.iter().filter(|name| !is_whole(name)).cloned().collect();

            if pass {
                let passing = &mut self.tries[at].passing;
                for name in rest {
                    if !passing.iter().any(|(other, _)| *other == name) {
                        passing.push((name, span));
                    }
                }
                return self.comes_to(at, errors);
            }

            if let Some(other) = errors.iter().find(|error| !caught.contains(error)) {
                let (first, other) = (said(caught[0]), said(other));
                let message = format!("`{first}` is caught below, and `{other}` is not");
                let wrong = Diagnostic::new(Kind::Error, span, message);
                self.found.push(wrong.or("say what happens then", format!("except {other}:")));
            } else if let Some(error) = rest.first() {
                self.covers_a_part(at, error, span);
            }
            return self.comes_to(at, errors);
        }

        errors.iter().for_each(|error| self.goes_on(error, span));
        self.leaves(0);
        Exit::Caller
    }

    /// Says that the `except` lines of a `try` are only for some kinds of an error.
    fn covers_a_part(&mut self, at: usize, error: &str, span: Span) {
        let below = self.tries[at].catches.iter().find(|name| self.covers(error, name));
        let (below, error) = (said(below.map_or(error, String::as_str)), said(error));
        let message = format!("`{below}` does not cover every `{error}`");
        let wrong = Diagnostic::new(Kind::Error, span, message);
        self.found.push(wrong.or("say what happens to the others", format!("except {error}:")));
    }

    /// Notes that these errors come to the `try` at this place.
    fn comes_to(&mut self, at: usize, errors: &[String]) -> Exit {
        let state = self.state_at(at);
        let one = &mut self.tries[at];
        for error in errors {
            if !one.came.contains(error) {
                one.came.push(error.clone());
            }
        }

        one.exits.push(state);
        let number = one.number;
        self.leaves(at + 1);
        Exit::Try(number)
    }

    /// Notes that the program leaves every `try` from this place on, and does what stands behind
    /// `finally` on the way.
    pub fn leaves(&mut self, from: usize) {
        for at in from..self.tries.len() {
            if self.tries[at].has_finally {
                let state = self.state_at(at);
                self.tries[at].leaving.push(state);
            }
        }
    }

    /// Notes the same for a `break` or a `continue`, which stays in the loop around it.
    pub fn leaves_in_loop(&mut self) {
        let loops = self.loops.len();
        let from = self.tries.iter().position(|one| one.loops >= loops);
        self.leaves(from.unwrap_or(self.tries.len()));
    }

    /// What is known here, without what is only there inside of the `try` at this place.
    pub fn state_at(&self, at: usize) -> State {
        let one = &self.tries[at];
        let mut state = self.state.clone();

        state.cut(one.vars);
        state
    }
}
