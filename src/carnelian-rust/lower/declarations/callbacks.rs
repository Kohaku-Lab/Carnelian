//! Short names for callback types repeated in a file's signatures.

use std::collections::BTreeMap;

use crate::lower::forms::{Function, Struct};

/// Replaces repeated signature types in function parameters, results and fields.
pub fn aliases(
    functions: &mut [Function],
    classes: &mut [Struct],
    source: &str,
) -> Vec<(String, String)> {
    let mut slots: Vec<&mut String> = Vec::new();
    for function in functions.iter_mut().filter(|one| !one.is_test && one.generics.is_empty()) {
        slots.extend(function.params.iter_mut().map(|one| &mut one.ty));
        slots.extend(&mut function.gives);
    }
    for class in classes {
        slots.extend(class.fields.iter_mut().map(|field| &mut field.ty));
    }

    let mut signatures = BTreeMap::<String, Vec<&mut String>>::new();
    for ty in slots {
        if ty.starts_with("std::sync::Arc<dyn Fn(") {
            signatures.entry(ty.clone()).or_default().push(ty);
        }
    }

    let mut aliases = Vec::new();
    let mut next = 1;
    for (ty, places) in signatures.into_iter().filter(|(_, places)| places.len() > 1) {
        while source.contains(&format!("Callback{next}")) {
            next += 1;
        }
        let name = format!("Callback{next}");
        next += 1;

        for place in places {
            *place = name.clone();
        }
        aliases.push((name, ty));
    }
    aliases
}
