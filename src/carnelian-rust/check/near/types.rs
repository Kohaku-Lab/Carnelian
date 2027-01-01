//! The classes and enums of other files, as the program of this one has them.

use crate::check::checker::{Checker, Head};
use crate::program::{Class, Const, Enum, Function, Variant};
use crate::source::Span;

impl Checker {
    /// The classes of other files that are known here.
    pub fn others(&self) -> Vec<Class> {
        let all = self.classes.iter().filter(|name| name.contains("::"));
        let all = all.filter(|name| crate::types::builtins::family(name).is_none());
        let all = all.filter_map(|name| Some((name, self.heads.get(name)?)));

        let made = all.map(|(name, head)| Class {
            name: self.class_names[name].clone(),
            doc: None,
            is_error: head.is_error,
            is_python: self.pythons.contains(name),
            releases: None,
            generics: head.generics.clone(),
            derives: Vec::new(),
            kept: self.kept.get(name).cloned().unwrap_or_default(),
            parent: self.parents.get(name).cloned(),
            above: head.above,

            consts: self.other_consts(name),
            fields: head.params.clone(),
            maker: None,
            methods: self.other_methods(name),
            is_equal: self.has_equal_when_chosen(name),
            says: self.says(name),
            span: Span::default(),
        });

        let mut made: Vec<Class> = made.collect();
        made.sort_by(|one, other| one.name.cmp(&other.name));
        made
    }

    /// The constants of a class from another file, sorted by name.
    fn other_consts(&self, class: &str) -> Vec<Const> {
        let all = self.class_consts.iter().filter(|((of, _), _)| of == class);
        let mut found: Vec<Const> = all.map(|(_, one)| one.clone()).collect();
        found.sort_by(|one, other| one.name.cmp(&other.name));
        found
    }

    /// The method signatures of a class from another file, sorted by name.
    fn other_methods(&self, class: &str) -> Vec<Function> {
        let mut found: Vec<(&str, &Head)> = self
            .methods
            .iter()
            .filter_map(|((of, method), head)| (of == class).then_some((method.as_str(), head)))
            .collect();
        found.sort_by_key(|(one, _)| *one);

        found
            .into_iter()
            .map(|(name, head)| Function {
                worker_calls: Vec::new(),
                yields: false,
                is_async: head.is_async,
                decorators: Vec::new(),
                name: name.to_owned(),
                doc: None,
                is_test: false,
                is_local: false,

                is_python: false,
                releases: None,
                detaches: false,

                copied_types: self
                    .copied_types
                    .get(&(Some(class.to_owned()), name.to_owned()))
                    .cloned()
                    .unwrap_or_default(),
                generics: head.generics.clone(),
                gives_itself: false,
                is_spare: false,
                above_of: None,

                contract: self.contract_of(class, name),
                method_kind: head.method_kind,
                own_fields: Default::default(),
                parents: Default::default(),
                receiver: head.receiver,
                params: head.params.clone(),
                vars: Vec::new(),
                gives: head.gives.clone(),
                lent: self.lent_by(head),
                gives_own: head.gives_own.clone(),

                raises: head.raises.clone(),
                body: Vec::new(),
                span: Span::default(),
            })
            .collect()
    }

    /// The enums of other files that are known here.
    pub fn other_enums(&self) -> Vec<Enum> {
        let all = self.variants.iter().filter(|(name, _)| name.contains("::"));
        let made = all.map(|(name, heads)| Enum {
            name: name.clone(),
            doc: None,
            is_python: self.pythons.contains(name),
            derives: Vec::new(),
            kept: self.kept.get(name).cloned().unwrap_or_default(),

            consts: Vec::new(),
            variants: heads
                .iter()
                .map(|(name, head)| Variant {
                    name: name.clone(),
                    parts: head.params.clone(),
                    span: Span::default(),
                })
                .collect(),

            methods: Vec::new(),
            is_equal: self.has_equal_when_chosen(name),
            says: self.says(name),
            ty: self.own_type(name),
            span: Span::default(),
        });

        let mut made: Vec<Enum> = made.collect();
        made.sort_by(|one, other| one.name.cmp(&other.name));
        made
    }
}
