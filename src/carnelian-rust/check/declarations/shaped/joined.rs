//! `implement`, which adds methods to a type of the same file.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree::{Function, Implement, Item, TypeName};

/// Puts the methods of every `implement` for a type of this file into that type. Those for other types
/// stay where they are.
pub fn joined(checker: &mut Checker, items: Vec<Item>) -> Vec<Item> {
    let (added, mut items): (Vec<Item>, Vec<Item>) =
        items.into_iter().partition(|item| matches!(item, Item::Implement(_)));

    let mut others = Vec::new();
    for item in added {
        let Item::Implement(one) = item else {
            continue;
        };

        let name = &one.target.name.text;
        let own = items.iter_mut().find(|item| item.name().text == *name);
        match own {
            Some(Item::Class(class)) => {
                class.added.extend(contract_of(&one));
                class.methods.extend(methods_of(one));
            }
            Some(Item::Enum(of)) => {
                of.contracts.extend(contract_of(&one));
                of.methods.extend(methods_of(one));
            }

            Some(_) => {
                let message = format!("`{name}` is no type, and has no methods");
                checker.wrong(Kind::Type, one.target.name.span, message);
            }

            None => {
                let same = others.iter_mut().find_map(|other| match other {
                    Item::Implement(other) if is_the_same(other, &one) => Some(other),
                    _ => None,
                });
                match same {
                    Some(other) => other.methods.extend(one.methods),
                    None => others.push(Item::Implement(one)),
                }
            }
        }
    }

    items.extend(others);
    items
}

/// Whether both only add methods to one type.
fn is_the_same(one: &Implement, other: &Implement) -> bool {
    let is_plain = one.contract.is_none() && other.contract.is_none();
    is_plain && one.target.name.text == other.target.name.text
}

/// The trait that such lines are for, if there is one.
fn contract_of(one: &Implement) -> Option<TypeName> {
    one.contract.clone()
}

/// The methods, each with the trait that it is for.
fn methods_of(one: Implement) -> impl Iterator<Item = Function> {
    let contract = one.contract;
    one.methods.into_iter().map(move |method| Function {
        contract: contract.clone().map(Box::new),
        is_added: true,
        ..method
    })
}
