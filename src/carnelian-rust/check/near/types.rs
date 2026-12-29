//! The classes and enums of other files, as the program of this one has them.

use crate::check::checker::Checker;
use crate::program::{Class, Enum, Variant};
use crate::source::Span;

impl Checker {
    /// The classes of other files that are known here.
    pub fn others(&self) -> Vec<Class> {
        let all = self.classes.iter().filter(|name| name.contains("::"));
        let all = all.filter_map(|name| Some((name, self.heads.get(name)?)));

        let made = all.map(|(name, head)| Class {
            name: name.clone(),
            doc: None,
            is_error: head.is_error,
            is_python: self.pythons.contains(name),
            releases: None,
            generics: head.generics.clone(),
            derives: Vec::new(),
            kept: self.kept.get(name).cloned().unwrap_or_default(),
            parent: self.parents.get(name).cloned(),

            fields: head.params.clone(),
            maker: None,
            methods: Vec::new(),
            is_equal: self.has_equal_when_chosen(name),
            says: self.says(name),
            span: Span::default(),
        });

        let mut made: Vec<Class> = made.collect();
        made.sort_by(|one, other| one.name.cmp(&other.name));
        made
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
