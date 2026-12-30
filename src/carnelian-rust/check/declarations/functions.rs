//! Functions: their heads and their bodies.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use crate::check::checker::{Checker, Head};
use crate::check::declarations::open::is_only_lent;
use crate::check::flow::{entered, mentions, State};
use crate::check::sharing::RelinkStepSpec;
use crate::diagnostics::Kind;
use crate::program::{Function, Keeps, MethodKind, Mode, Relink, RelinkStep, Role, Stmt, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_param;
use crate::types::{short, Type};

impl Checker {
    /// How much of what the function at hand gives may be something that it was given.
    fn keeps(&self) -> Keeps {
        match (self.returning.contains(&self.at), self.keeping.contains(&self.at)) {
            (true, _) => Keeps::Itself,
            (_, true) => Keeps::Inside,
            _ => Keeps::Nothing,
        }
    }

    /// What a function takes and gives.
    pub fn function_head(&mut self, function: &tree::Function) -> Head {
        let mut generics = self.type_params(&function.generics);
        for one in &mut generics {
            let is_of_crate = one.traits.iter().any(|of| of.starts_with("::"));
            one.can.stays = is_of_crate && is_only_lent(function, &one.name);
        }

        let (mut params, (own, view)) = self.with_open(&generics, |checker| {
            let gives = function.gives.as_ref().map(|written| {
                let (own, view) = checker.result_type(written);
                let gives = own.settled();
                if gives.foreign().is_some_and(|one| one.borrows) {
                    checker.can_keep(&gives, written.name.span);
                }
                checker.can_leave(&gives, written.name.span);
                (own, view)
            });
            (checker.params(&function.params, "parameters", false), gives.unwrap_or_default())
        });

        let gives = own.settled();
        let gives_own = (own != gives).then(|| Box::new(own.held().clone()));
        self.owned_parameters(function, &gives, &mut params);
        let no_args = function.receiver.is_none() && function.params.is_empty();
        let test = no_args && function.name.text.starts_with("test_");
        let is_test = test && generics.is_empty() && gives == Type::None;

        Head {
            is_async: function.is_async,
            is_test,
            only_wraps: super::named::only_wraps(function),
            params,
            generics,
            written: function.params.iter().map(write_param).collect(),

            gives,
            view,
            gives_own,
            raises: self.raised(&function.raises),
            ..Head::default()
        }
    }

    /// Checks that a function which is only there when tests run is used by nothing else.
    pub fn is_there_for(&mut self, name: &str, head: &Head, span: Span) {
        if head.is_test && !self.is_in_test {
            let name = short(name);
            let message = format!("`{name}` is a test, which is only there when tests run");
            let write = format!("def {}():", name.replacen("test_", "check_", 1));
            self.wrong_type(span, message, "give what others use another name", write);
        }
    }

    /// The lines of a function. What is found out on the way can change what was read before.
    fn body(&mut self, function: &tree::Function, head: &Head, class: Option<&str>) -> Vec<Stmt> {
        let found = self.found.len();
        loop {
            self.found.truncate(found);
            self.left_out.clear();
            self.again = false;

            let lines = self.with_open(&head.generics, |checker| {
                let mut lines = checker.open_function(function, head, class);
                lines.extend(checker.block(&function.body));
                lines
            });

            self.mean_places();
            if !self.again {
                self.find_cursors(&lines);
                self.find_relinks(&lines);
            }
            if !self.again {
                return lines;
            }
        }
    }

    /// A function with its body. A method belongs to `class`.
    pub fn function(
        &mut self,
        function: &tree::Function,
        head: Head,
        class: Option<&str>,
    ) -> Function {
        self.prepare_function(function, &head, class);
        let body = self.body(function, &head, class);
        self.cls_owner = None;
        self.all_are_told();

        if !function.body.is_empty() {
            self.gives_something(function, &body);
        }
        self.check_stored(&body);
        self.need_no_copy(&body);
        let lent = self.lent_by(&head);
        self.lends_out(&body);
        if let (Some(lent), Some(written)) = (&lent, &function.gives) {
            self.has_something_to_lend(lent, &head, written.name.span);
        }

        let (cursors, relinks) = self.resolved_cursors();
        let is_spare = function.is_copy && !function.is_added
            || function.gives_itself && function.body.len() == 1;
        Function {
            is_async: function.is_async,
            name: function.name.text.clone(),
            decorators: function.decorators.iter().map(|mark| self.full(&mark.text)).collect(),
            doc: function.doc.clone(),
            is_test: self.is_in_test,
            is_python: class.is_none() && function.exported.is_some(),
            releases: function.releases,

            keeps: self.keeps(),
            copied_types: self.copied_types.get(&self.at).cloned().unwrap_or_default(),
            generics: head.generics,
            contract: None,
            method_kind: function.method_kind,
            gives_itself: function.gives_itself,
            is_spare,
            above_of: function.above_of.clone(),

            own_fields: self.own_fields(),
            receiver: head.receiver,
            params: head.params,
            vars: std::mem::take(&mut self.vars),
            gives: head.gives,
            lent,
            gives_own: head.gives_own,

            raises: head.raises,
            cursors,
            relinks,
            body,
            span: function.name.span,
        }
    }

    /// Resolves cursor sites and relink specs into variable IDs for lowering.
    fn resolved_cursors(&self) -> (HashSet<VarId>, Vec<Relink>) {
        let var_at = |site| self.vars.iter().position(|v| v.role == Role::Local && v.site == site);

        let cursors = self
            .vars
            .iter()
            .enumerate()
            .filter(|(_, v)| v.role == Role::Local && self.cursors.contains(&v.site))
            .map(|(id, _)| id)
            .collect();

        let relinks = self
            .relinks
            .iter()
            .filter_map(|s| {
                let (rest, take_var) = (var_at(s.rest_site)?, s.take_site.and_then(var_at));

                let step = match s.step {
                    RelinkStepSpec::Always { acc_site } => {
                        RelinkStep::Always { acc: var_at(acc_site)? }
                    }
                    RelinkStepSpec::Branch { then_site, else_site } => RelinkStep::Branch {
                        then_acc: then_site.and_then(var_at),
                        else_acc: else_site.and_then(var_at),
                    },
                };

                Some(Relink {
                    loop_span: s.loop_span,
                    take_var,
                    field: s.field.clone(),
                    rest,
                    step,
                })
            })
            .collect();
        (cursors, relinks)
    }

    /// Resets per-function checker state before reading the body.
    fn prepare_function(&mut self, function: &tree::Function, head: &Head, class: Option<&str>) {
        if let (None, Some(receiver)) = (class, &function.receiver) {
            if receiver.is_cls {
                let message = "`cls` is only for a `@classmethod`".to_owned();
                self.wrong_type(receiver.span, message, "give it a type", "cls: int".to_owned());
            } else {
                self.wrong(Kind::Type, receiver.span, "only a method in a class has `self`");
            }
        }

        self.cls_owner =
            (function.method_kind == MethodKind::Class).then(|| class.map(str::to_owned)).flatten();
        self.at = (class.map(str::to_owned), function.name.text.clone());
        self.in_async = head.is_async;
        self.is_in_test = class.is_none() && head.is_test;
        self.gives = head.gives.clone();
        self.view = head.view;

        self.raises = head.raises.clone();
        self.mentions = mentions(&function.body);
        self.entered = entered(&function.body);
        self.empty.clear();
        self.apart.clear();
        self.in_place.clear();
        self.parts.clear();

        self.cursors.clear();
        self.relinks.clear();
        self.told.clear();
    }

    /// Takes `self` and the parameters as the only names. Gives the lines for those that need a
    /// variable of their own.
    fn open_function(
        &mut self,
        function: &tree::Function,
        head: &Head,
        class: Option<&str>,
    ) -> Vec<Stmt> {
        self.vars.clear();

        self.names.clear();
        self.gone.clear();
        self.past.clear();
        self.closed.clear();
        self.aliases.clear();
        self.state = State::default();
        self.number_of_tries = 0;

        if let (Some(class), Some(mode)) = (class, head.receiver) {
            let name = tree::Name { text: "self".to_owned(), span: function.name.span };
            self.parameter(&name, self.own_type(class), Role::Me(mode), mode);
        }

        // Lines of Rust get what is handed over as it comes.
        let is_rust = matches!(function.body.as_slice(), [one] if matches!(one.kind, tree::StmtKind::Rust(_)));
        let is_shared = self.by_steps && !is_rust;

        let mut lines = Vec::new();
        for (param, written) in head.params.iter().zip(&function.params) {
            let (name, mode) = (&written.name, param.mode);
            let var = self.parameter(name, param.ty.clone(), Role::Param(mode), mode);
            self.vars[var].is_view = param.is_view;
            let is_own = mode == Mode::Take && param.ty.can_be_own();
            let is_lent = param.is_view && mode == Mode::Mutable && param.ty.has_own_parts();

            if is_shared && (is_own || is_lent) || self.apart.contains(&name.span.start) {
                let kind = self.own_copy(name, var);
                lines.push(Stmt { kind, span: name.span });
            }
        }
        lines
    }

    /// A variable for something that the function is given.
    fn parameter(&mut self, name: &tree::Name, ty: Type, role: Role, mode: Mode) -> VarId {
        let var = self.variable(&name.text, ty, role, name.span);
        self.given(var, mode);
        self.name_var(name, var);
        var
    }

    /// The fields of all classes known here that are `own`.
    fn own_fields(&mut self) -> Arc<BTreeSet<(String, String)>> {
        let heads = &self.heads;
        let all = self.own_fields.get_or_insert_with(|| {
            let classes = heads.iter().filter(|(_, head)| head.is_class);
            let fields = classes.flat_map(|(class, head)| {
                let own = head.params.iter().filter(|one| matches!(one.ty, Type::Own(_)));
                own.map(|one| (class.to_string(), one.name.clone()))
            });
            Arc::new(fields.collect())
        });
        all.clone()
    }

    /// Checks that a function cannot end without the value it promises.
    pub fn gives_something(&mut self, function: &tree::Function, body: &[Stmt]) {
        if self.gives.takes(&Type::None) || body.iter().any(Stmt::ends_block) {
            return;
        }

        let name = &function.name;
        let message = format!("`{}` can end without giving {}", name.text, self.gives);
        self.wrong_type(name.span, message, "give it on the last line", "return ...".to_owned());
    }
}
