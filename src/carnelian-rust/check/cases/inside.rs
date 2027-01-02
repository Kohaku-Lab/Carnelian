//! Cases for what is in a tuple, or in one of an enum.

use crate::check::cases::parts::Found;
use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Case;
use crate::syntax::tree::{self, CaseKind, CasePart};
use crate::types::{Named, Type};

impl Checker {
    /// Cases for the values of a tuple.
    pub fn tuple_case(
        &mut self,
        case: &tree::Case,
        all: &[tree::Case],
        parts: &[Type],
        found: &mut Found,
    ) -> Case {
        if all.len() != parts.len() || all.iter().any(is_rest) {
            let message =
                format!("the tuple holds {} values, and needs a case for each", parts.len());
            let write = format!("case ({}):", vec!["_"; parts.len()].join(", "));
            self.wrong_type(case.span, message, "how many there are", write);
            return self.nameless(case, found);
        }

        let was_inside = std::mem::replace(&mut found.is_inside, !found.is_for_all);
        let columns = match found.is_for_all {
            true => std::mem::take(&mut found.columns),
            false => Vec::new(),
        };

        let made = all.iter().zip(parts).enumerate().map(|(at, (one, ty))| {
            found.is_whole = false;
            if let Some(column) = columns.get(at) {
                found.from = Some(column.clone());
                found.is_whole = true;
            }
            self.case(one, ty, found)
        });

        let made = Case::Tuple(made.collect());
        found.is_inside = was_inside;
        if !columns.is_empty() {
            found.columns = columns;
        }
        made
    }

    /// A public Rust tuple struct with a positional pattern for every field.
    pub fn wrapped_case(
        &mut self,
        case: &tree::Case,
        ty: &Type,
        found: &mut Found,
    ) -> Option<Case> {
        let CaseKind::Made { path, parts: Some(parts) } = &case.kind else { return None };
        let [name] = path.as_slice() else { return None };
        let of = ty.foreign()?;
        if self.taken_type(&name.text)? != of.path {
            return None;
        }
        let types = self.tuple_fields(ty)?;

        if parts.len() != types.len() || parts.iter().any(|one| one.name.is_some()) {
            let why = format!("`{}` takes {} positional fields", name.text, types.len());
            let write = format!("case {}({}):", name.text, vec!["_"; types.len()].join(", "));
            self.wrong_type(case.span, why, "match each position", write);
            return Some(self.nameless(case, found));
        }

        let all: Vec<_> = parts.iter().map(|one| one.case.clone()).collect();
        let Case::Tuple(parts) = self.tuple_case(case, &all, &types, found) else {
            return Some(Case::Invalid);
        };
        Some(Case::Wrapped { path: of.path.clone(), name: name.text.clone(), types, parts })
    }

    /// `Shape.Circle(r)`, for a value of the enum `of`.
    pub fn variant_case(
        &mut self,
        case: &tree::Case,
        path: &[tree::Name],
        parts: Option<&[CasePart]>,
        of: &Named,
        found: &mut Found,
    ) -> Case {
        let short = Type::Enum(Box::new(of.clone())).to_string();
        let Some(name) = self.case_name(path, of) else {
            return self.no_variant(case, &short, found);
        };

        let Some(head) = self.variant_head(&of.name, &name) else {
            return self.nameless(case, found);
        };

        let (head, is_class, written) = if of.members.is_empty() {
            (head, false, format!("{short}.{}", name.text))
        } else if let Type::Class(class, _) = &head.params[0].ty {
            (self.heads[&class.path].clone(), true, path[0].text.clone())
        } else {
            (head, false, path[0].text.clone())
        };

        let Some(cases) = self.in_order(case, &written, &head, parts) else {
            return self.nameless(case, found);
        };

        let was_inside = std::mem::replace(&mut found.is_inside, true);
        let made = head.params.iter().zip(cases).map(|(part, one)| match one {
            Some(one) => {
                if is_class {
                    let field = tree::Name { text: part.name.clone(), span: one.span };
                    return self.field_case(&head.gives, field, part.ty.held(), one, found);
                }

                // One of the same enum is on its own, and Rust cannot look there.
                let is_name = matches!(one.kind, CaseKind::Any | CaseKind::Name(_));
                if matches!(&part.ty, Type::Enum(inner) if inner.name == of.name) && !is_name {
                    let what = format!("a case for a `{short}` inside of another");
                    let write = format!("match {}:", part.name);
                    self.not_yet(one.span, &what, write);
                }

                self.case(one, part.ty.held(), found)
            }
            // An omitted field is an implicit wildcard.
            None => Case::Any,
        });

        let parts = made.collect();
        let types = head.params.into_iter().map(|part| part.ty).collect();
        found.is_inside = was_inside;
        Case::Variant { of: of.name.clone(), name: name.text.clone(), types, parts }
    }

    /// The variant named by `Shape.Circle` or the member tested by `int(n)`.
    fn case_name(&mut self, path: &[tree::Name], of: &Named) -> Option<tree::Name> {
        if !of.members.is_empty() {
            let [name] = path else { return None };
            let ty = self.test_type(&name.text, name.span)?;
            return of
                .members
                .contains(&ty)
                .then(|| tree::Name { text: ty.tag(), span: name.span });
        }

        let [first, name] = path else { return None };
        let same = self.full(&first.text) == of.name
            || self.renamed_as(&first.text) == Some(&of.name)
            || self.taken_type(&first.text) == Some(of.name.as_str());
        same.then(|| name.clone())
    }

    /// The case for each part of a variant. Without one it takes any value.
    pub(super) fn in_order<'a>(
        &mut self,
        case: &tree::Case,
        written: &str,
        head: &Head,
        parts: Option<&'a [CasePart]>,
    ) -> Option<Vec<Option<&'a tree::Case>>> {
        let names: Vec<&str> = head.params.iter().map(|part| part.name.as_str()).collect();
        let form = match names.is_empty() {
            true => written.to_owned(),
            false => format!("{written}({})", names.join(", ")),
        };

        let Some(parts) = parts.filter(|_| !names.is_empty()) else {
            let empty_class = matches!(head.gives, Type::Class(..)) && matches!(parts, Some([]));
            if parts.is_none() == names.is_empty() || empty_class {
                return Some(Vec::new());
            }
            let message = match names.is_empty() {
                true => format!("`{written}` holds nothing"),
                false => format!("`{written}` holds something, and this does not say so"),
            };
            self.wrong_type(case.span, message, "how it is written", format!("case {form}:"));
            return None;
        };

        // Without names there is one for each of them. With empty brackets nobody looks at any.
        let mut cases = vec![None; names.len()];
        let is_named = parts.iter().any(|part| part.name.is_some());
        if !is_named && !parts.is_empty() && parts.len() != names.len() {
            let message = format!("`{written}` holds {} values, not {}", names.len(), parts.len());
            self.wrong_type(case.span, message, "a case for each", format!("case {form}:"));
            return None;
        }

        self.place_parts(written, &form, &names, parts, &mut cases, head.is_class)?;
        Some(cases)
    }

    /// Checks each named or positional pattern against the declaration's fields.
    fn place_parts<'a>(
        &mut self,
        written: &str,
        form: &str,
        names: &[&str],
        parts: &'a [CasePart],
        cases: &mut [Option<&'a tree::Case>],
        is_class: bool,
    ) -> Option<()> {
        let mut keyword = false;
        for (at, part) in parts.iter().enumerate() {
            if keyword && part.name.is_none() && is_class {
                let why = "a positional field must come before the named fields";
                self.wrong_type(
                    part.case.span,
                    why.to_owned(),
                    "put the fields in order",
                    format!("case {form}:"),
                );
                return None;
            }

            keyword |= part.name.is_some();
            let place = match &part.name {
                Some(name) => names.iter().position(|one| *one == name.text),
                None => (at < names.len()).then_some(at),
            };

            match place {
                Some(place) if cases[place].is_none() => cases[place] = Some(&part.case),
                _ => {
                    let message = format!("`{written}` has no such part, or it is there twice");
                    let wrong = Diagnostic::new(Kind::Name, part.case.span, message);
                    self.found.push(wrong.or("how it is written", format!("case {form}:")));
                    return None;
                }
            }
        }

        Some(())
    }

    /// Says that a case is for nothing that is in this enum.
    fn no_variant(&mut self, case: &tree::Case, short: &str, found: &mut Found) -> Case {
        let message = format!("this case is not for a `{short}`");
        let write = format!("case {short}.Name:");
        self.wrong_type(case.span, message, "how one of them is written", write);
        self.nameless(case, found)
    }

    /// Checks that a name for the whole value is not meant as one of its enum.
    pub fn is_no_variant(&mut self, name: &tree::Name, ty: &Type) {
        let Type::Enum(of) = ty.bare() else {
            return;
        };

        let mut heads = self.variants.get(&of.name).into_iter().flatten();
        if heads.any(|(one, _)| *one == name.text) {
            let message = format!("`{}` would be a new name, for any `{ty}`", name.text);
            let write = format!("case {}.{}:", ty.bare(), name.text);
            self.wrong_type(name.span, message, "name the one that is meant", write);
        }
    }

    /// The enum that another name for a type means.
    fn renamed_as(&self, name: &str) -> Option<&String> {
        if let Some(Type::Enum(one)) = self.near_types.get(name) {
            return Some(&one.name);
        }
        let written = self.written_types.get(name)?;
        self.enums.get(&written.name.text).map(|one| &one.name)
    }
}

/// Whether a case is `*name`.
fn is_rest(case: &tree::Case) -> bool {
    matches!(case.kind, CaseKind::Rest(_))
}
