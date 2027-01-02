//! Functions: their heads and their bodies.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::open::is_only_lent;
use crate::check::flow::{entered, mentions, State};
use crate::check::values::FirstLine;
use crate::check::views::View;
use crate::diagnostics::Kind;
use crate::program::{Function, MethodKind, Mode, Role, Stmt, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_param;
use crate::types::{short, Type};

impl Checker {
    /// What a function takes and gives.
    pub fn function_head(&mut self, function: &tree::Function) -> Head {
        self.property_head(function);
        let mut generics = self.type_params(&function.generics);
        for one in &mut generics {
            let is_of_crate = one.traits.iter().any(|of| of.starts_with("::"));
            one.can.stays = is_of_crate && is_only_lent(function, &one.name);
        }

        let (params, (own, view)) = self.with_open(&generics, |checker| {
            let gives = checker.promised(function);
            let params = if function.name.text == "__exit__" {
                checker.exit_parameters(function)
            } else {
                checker.params(&function.params, "parameters", false)
            };
            (params, gives)
        });

        let (own, raises) = self.factory_result(function, own, &params);
        let gives = own.settled();
        let gives_own = (own != gives).then(|| Box::new(own.held().clone()));
        self.kept_callbacks(function, &gives, &params);
        let no_args = function.receiver.is_none() && function.params.is_empty();
        let test = no_args && function.name.text.starts_with("test_");
        let is_test = test && generics.is_empty() && gives == Type::None;

        Head {
            is_async: function.is_async,
            is_test,
            exits: self.never_returns(function),
            only_wraps: super::named::only_wraps(function),
            params,
            generics,
            written: function.params.iter().map(write_param).collect(),

            gives,
            view,
            gives_own,
            raises,
            ..Head::default()
        }
    }

    /// What a function says that it gives.
    fn promised(&mut self, function: &tree::Function) -> (Type, View) {
        let Some(written) = &function.gives else { return Default::default() };
        if self.never_returns(function) {
            return Default::default();
        }

        let (own, view) = self.result_type(written);
        let gives = own.settled();
        if gives.foreign().is_some_and(|one| one.borrows) {
            self.can_keep(&gives, written.name.span);
        }
        self.can_leave(&gives, written.name.span);
        (own, view)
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
            self.local_params.clear();
            self.callback_issues.clear();
            self.work = Default::default();
            self.again = false;

            let lines = self.with_local_functions(|checker| {
                checker.with_open(&head.generics, |checker| {
                    let mut lines = checker.open_function(function, head, class);
                    lines.extend(checker.block(&function.body));
                    lines
                })
            });

            if !self.again {
                self.finish_work();
                return lines;
            }
        }
    }

    /// The decorator and the error type it expects from the wrapped function.
    fn wrappers(&self, function: &tree::Function) -> Vec<(String, Option<String>)> {
        function
            .decorators
            .iter()
            .map(|mark| {
                let path = self.full(&mark.text);

                let failure = match self.heads.get(&path).map(|head| &head.gives) {
                    Some(Type::Function(sig)) => sig.failure.clone(),
                    _ => None,
                };
                (path, failure)
            })
            .collect()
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
        self.property_body(function);
        self.cls_owner = None;
        self.all_are_told();

        self.gives_something(function, &body);
        if function.name.text == "__exit__" {
            self.check_exit_borrows(&body);
        }
        let captures = self.check_stored(&body);
        self.check_hidden(&body);
        let lent = self.lending(function, &head, &body);

        let is_spare = function.is_copy && !function.is_added
            || function.gives_itself && function.body.len() == 1;
        Function {
            yields: self.yields.is_some(),
            is_async: function.is_async,
            name: function.name.text.clone(),
            decorators: self.wrappers(function),
            doc: function.doc.clone(),
            is_test: self.is_in_test,

            is_python: class.is_none() && function.exported.is_some(),
            releases: function.releases,

            copied_types: self.copied_types.get(&self.at).cloned().unwrap_or_default(),
            generics: head.generics,
            method_kind: function.method_kind,
            gives_itself: function.gives_itself,
            is_spare,
            above_of: function.above_of.clone(),

            own_fields: self.own_fields(),
            receiver: head.receiver,
            params: head.params,
            vars: std::mem::take(&mut self.vars),
            captures,
            gives: head.gives,
            exits: head.exits,
            lent,
            gives_own: head.gives_own,

            raises: self.raises.clone(),
            body,
            span: function.name.span,
            ..Function::default()
        }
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
        let top = class.and_then(|one| self.classes_above(one).last().cloned());
        self.kinds.top_of_me = top.filter(|_| function.is_copy);
        self.at = (class.map(str::to_owned), function.name.text.clone());
        self.in_async = head.is_async;
        self.is_in_test = class.is_none() && head.is_test;
        self.gives = head.gives.clone();

        let at = self.at.clone();
        self.absent_head(&at, head);

        self.yields = None;
        self.view = head.view;

        self.raises = head.raises.clone();
        self.first_line = FirstLine::of(function, self.is_in_test);
        self.prepare_producer(function, &head.gives);
        self.mentions = mentions(&function.body);
        self.entered = entered(&function.body);
        self.empty.clear();
        self.apart.clear();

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
        self.lists.sources.clear();
        self.lists.aliases.clear();
        self.lists.borrowed = false;

        self.names.clear();
        self.hidden.clear();
        self.gone.clear();
        self.past.clear();
        self.closed.clear();
        self.aliases.clear();
        self.state = State::default();
        self.number_of_tries = 0;

        if let (Some(class), Some(mode)) = (class, head.receiver) {
            let span = function.receiver.as_ref().map_or(function.name.span, |one| one.span);
            let name = tree::Name { text: "self".to_owned(), span };
            let var = self.parameter(&name, self.own_type(class), Role::Me(mode), mode);
            self.vars[var].is_view = self.vars[var].ty.views_self();
        }

        // Lines of Rust get what is handed over as it comes.
        let is_rust = matches!(function.body.as_slice(), [one] if matches!(one.kind, tree::StmtKind::Rust(_)));
        let is_shared = !is_rust;

        // The variables of a function begin with its parameters, in their order.
        let mut copied = Vec::new();
        for (param, written) in head.params.iter().zip(&function.params) {
            let (name, mode) = (&written.name, param.mode);
            let var = self.parameter(name, param.ty.clone(), Role::Param(mode), mode);
            self.vars[var].is_view = param.is_view;
            let is_own = mode == Mode::Take && param.ty.can_be_own();
            let is_lent = param.is_view && param.ty.is_lent_as_place(mode);

            if is_shared && (is_own || is_lent) || self.apart.contains(&name.span.start) {
                copied.push((name, var));
            }
        }

        let copied = copied.into_iter();
        copied.map(|(name, var)| Stmt { kind: self.own_copy(name, var), span: name.span }).collect()
    }

    /// A variable for something that the function is given.
    fn parameter(&mut self, name: &tree::Name, ty: Type, role: Role, _mode: Mode) -> VarId {
        let var = self.variable(&name.text, ty, role, name.span);
        self.name_var(name, var);
        var
    }

    /// Checks that a function cannot end without the value it promises.
    pub fn gives_something(&mut self, function: &tree::Function, body: &[Stmt]) {
        let is_only_said = function.body.is_empty();
        if is_only_said || self.gives.takes(&Type::None) || body.iter().any(Stmt::ends_block) {
            return;
        }
        if matches!(self.gives, Type::Iterator(_))
            && crate::check::declarations::types::has_yield(&function.body)
        {
            return;
        }

        let name = &function.name;
        let message = format!("`{}` can end without giving {}", name.text, self.gives);
        self.wrong_type(name.span, message, "give it on the last line", "return ...".to_owned());
    }
}
