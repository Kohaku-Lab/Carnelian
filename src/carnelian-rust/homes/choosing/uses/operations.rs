//! The contract shared by the caller's storage decisions and the Rust of an operation.

use crate::contracts::{of_function, of_method, of_operator, Contract, Gives, Moves, Runs, Use};
use crate::imports::Shape;
use crate::program::{Comparison, Op};
use crate::steps::{Body, Does, Seen, Slot};
use crate::types::Type;

/// One row per step operation. Program and crate calls have signatures of their own.
pub fn operation(body: &Body, does: &Does, args: &[Slot], into: Option<Slot>) -> Option<Contract> {
    let ty = |slot: &Slot| &body.slots[*slot].ty;
    let first = args.first().map_or(&Type::None, ty);
    let gives = into.as_ref().map_or(&Type::None, ty);

    if matches!(does, Does::New { class, .. } if class == Type::TEMPLATE) {
        return Some(Contract::template());
    }

    // What is only lent stays with its owner.
    if matches!(does, Does::Holds) && args.first().is_some_and(|slot| !body.slots[*slot].is_own) {
        return Some(Contract::of("{0}").uses(&[Use::Reuse]).gives(Gives::New));
    }
    let mut row = row(does, first, args.get(1).map(ty), gives, args.len())?;
    if matches!(does, Does::Next { .. }) && into.is_some_and(|slot| body.slots[slot].is_own) {
        row = row.gives(Gives::New);
    }
    Some(row)
}

/// The arithmetic traits of Rust take both operands by value.
fn arithmetic(op: Op, first: &Type, second: Option<&Type>, gives: &Type) -> Option<Contract> {
    if !matches!(first.bare(), Type::Rust(_))
        && !matches!(second.map(Type::bare), Some(Type::Rust(_)))
    {
        return of_operator(op, first.bare(), gives.bare());
    }

    let rust = match op {
        Op::Add => "{0} + {1}",
        Op::Subtract => "{0} - {1}",
        Op::Multiply => "{0} * {1}",
        Op::Divide => "{0} / {1}",
        Op::Remainder => "{0} % {1}",
        _ => return None,
    };
    Some(Contract::of(rust).uses(&[Use::Take]))
}

/// A contiguous byte slice may borrow a crate's buffer. A stepped slice owns its data.
fn slice(first: &Type, stepped: bool) -> Contract {
    let borrowed = !stepped && matches!(first, Type::Rust(_));
    Contract::of("{slice}").gives(if borrowed { Gives::Piece(0) } else { Gives::Shared })
}

/// An immutable allocation lends its data until all readers drop their handles.
fn reader(does: &Does) -> Contract {
    let moved = |code| Contract::of(code).uses(&[Use::Take]).gives(Gives::New);
    match does {
        Does::SharedOwner => moved("std::sync::Arc::new({0})"),
        Does::AnotherReader => Contract::of("std::sync::Arc::clone({0})").gives(Gives::New),
        Does::ReadShared => Contract::of("{0}.as_ref()").gives(Gives::Part(0)),
        Does::AfterReaders => {
            moved("std::sync::Arc::into_inner({0}).expect(\"worker still holds data\")")
        }
        _ => unreachable!(),
    }
}

/// An operation on the types at this call site.
fn row(
    does: &Does,
    first: &Type,
    second: Option<&Type>,
    gives: &Type,
    arity: usize,
) -> Option<Contract> {
    use Does::*;
    Some(match does {
        Value(_) | OfClass { .. } => match first {
            Type::Function(signature) => Contract::callback(signature),
            _ => return None,
        },
        Function { .. } | Method { .. } | Static { .. } | New { .. } | Crate(_) => return None,
        Await(inner) | Deferred(inner, ..) => return row(inner, first, second, gives, arity),
        SharedOwner | AnotherReader | ReadShared | AfterReaders => reader(does),
        Builtin(function) => of_function(*function, first, arity, gives),
        Part(method) => of_method(*method, first.bare(), arity.checked_sub(1)?)?,

        Compute(op) => arithmetic(*op, first, second, gives)?,
        Join => of_operator(Op::Add, first, gives)?,
        Repeat => of_operator(Op::Multiply, first, gives)?,

        AddFloat | TotalFloat | Negate | Not | Truth => scalar(does, first)?,
        Compare(sign) => compared(*sign),
        Contains => Contract::of("{contains}").runs(&[Runs::Equals, Runs::Hashes]),
        IsNone { is_not: true } => Contract::of("{0}.is_some()"),
        IsNone { is_not: false } => Contract::of("{0}.is_none()"),
        IsVariant(_) => Contract::of("{variant}"),
        IsInstance(_) => Contract::of("{0:is}"),
        As => Contract::of("{as}").uses(&[Use::Keep]).gives(Gives::Pointer),

        HashOwn | Format(_) | FormatSize { .. } | Because | Says | Options(_) => text(does, arity)?,
        Slice { has } => slice(first, has[2]),
        Delete => deleted(first),
        DeleteSlice { .. } => Contract::change("{slice}", Moves::All),
        PutSlice { .. } => Contract::change("{slice}", Moves::All).shares(),
        Swap => Contract::change("crn::swap({0}, {1}, {2}, {line})", Moves::Both(1, 2)),

        Best { .. } | Order { .. } | Consider { .. } => ordered(does),
        Winner => Contract::of("crn::winner({0}, {line})").uses(&[Use::Keep]).fails(),
        MovesAll => moved(),
        Count => Contract::of("({0}.len() as i64)"),
        HasCount(_) => Contract::of("{has_count}").gives(Gives::Nothing),
        Items => items(first, gives),
        Range { is_back } => range(first, *is_back, arity),

        Iterate(action) => Contract::iteration(*action, first),
        Next { fails, item } => next(*fails, item.as_deref(), first, gives),
        Walk | WalkBack => walk(first, matches!(does, WalkBack)),
        Entry(seen) => entry(*seen, second?),

        LetGo => Contract::of("drop({0})").gives(Gives::Nothing),
        HandsOver | Holds => Contract::of("{0}").uses(&[Use::Take]).gives(Gives::New),
        Looks(changes) => looked_at(*changes),
    })
}

/// Single-value operations and the two parts of a floating-point total.
fn scalar(does: &Does, first: &Type) -> Option<Contract> {
    Some(match does {
        Does::AddFloat => Contract::of("crn::add_float({0}, {1})"),
        Does::TotalFloat => Contract::of("crn::total_float({0})"),
        Does::Negate => negate(first),
        Does::Not => Contract::of("!{0}"),
        Does::Truth => Contract::of("{0:truth}"),
        _ => return None,
    })
}

/// Text, errors and hashing.
fn text(does: &Does, arity: usize) -> Option<Contract> {
    Some(match does {
        Does::HashOwn => Contract::of("crn::hash_own({0})"),
        Does::Format(_) => Contract::of("{format}").runs(&[Runs::Shows]),
        Does::FormatSize { width: true } => Contract::of("crn::format_size({0}, true, {line})"),
        Does::FormatSize { width: false } => Contract::of("crn::format_size({0}, false, {line})"),
        Does::Because if arity == 1 => Contract::of("{0}.__set_cause(None)").uses(&[Use::Keep]),
        Does::Because => Contract::of("{0}.because({1})").uses(&[Use::Keep, Use::Keep]),
        Does::Says => Contract::of("{0}.to_string()").runs(&[Runs::Shows]),
        Does::Options(_) => Contract::of("{options}").gives(Gives::Shared),
        _ => return None,
    })
}

/// A borrow lasts as long as its result.
fn looked_at(changes: bool) -> Contract {
    let looks = match changes {
        true => Contract::change("{0}", Moves::Nothing),
        false => Contract::of("{0}"),
    };
    looks.gives(Gives::Part(0))
}

/// A sort moves the items out of the source list and back, changing both lists.
fn moved() -> Contract {
    Contract::change("crn::move_all({0}, {1}, {line})", Moves::All).uses(&[Use::Change])
}

/// An integer negation can overflow.
fn negate(first: &Type) -> Contract {
    match first {
        Type::Int => Contract::of("(-crn::int({0})).at({line})"),
        Type::Rust(_) => Contract::of("-{0}").uses(&[Use::Take]),
        _ => Contract::of("-{0}"),
    }
}

/// Ordering may check equality of earlier parts before it reaches the first difference.
fn compared(sign: Comparison) -> Contract {
    let comparison = Contract::of("{compare}");
    match sign {
        Comparison::Is | Comparison::IsNot => comparison,
        Comparison::Equal | Comparison::Differs => comparison.runs(&[Runs::Equals]),
        Comparison::In | Comparison::NotIn => comparison.runs(&[Runs::Equals, Runs::Hashes]),
        _ => comparison.runs(&[Runs::Equals, Runs::Orders]),
    }
}

/// Drops a removed item only after the container has been changed.
fn deleted(first: &Type) -> Contract {
    match first {
        Type::Dict(..) => Contract::change("let _ = crn::remove({0}, {&1}, {line})", Moves::Key(1))
            .runs(&[Runs::Hashes, Runs::Equals]),
        _ => Contract::change("let _ = crn::pop({0}, {1}, {line})", Moves::Behind(1)),
    }
}

/// A list that is brought into order, or the number of the item that would be the first then.
fn ordered(does: &Does) -> Contract {
    let made = match does {
        Does::Best { .. } => Contract::of("crn::first_at({candidates}, {line}, {order})"),
        Does::Consider { .. } => {
            Contract::of("crn::best({0}, {1}, {2}, {order})").uses(&[Use::Keep])
        }
        _ => Contract::change("{sort}", Moves::All),
    };
    made.runs(&[Runs::Orders])
}

/// Each source as a fresh list.
fn items(first: &Type, gives: &Type) -> Contract {
    let rust = match first {
        Type::Str => "{0}.chars().map(|c| c.to_string()).collect::<Vec<_>>()",
        Type::Bytes => match gives {
            Type::List(one) if **one == Type::BigInt => {
                "{0}.iter().map(|&b| carnelian_std::bigint::BigInt::from(i32::from(b))).collect::<Vec<_>>()"
            }
            Type::List(one) if matches!(**one, Type::Sized(_)) => {
                "{0}.iter().map(|&b| i32::from(b)).collect::<Vec<_>>()"
            }
            _ => "{0}.iter().map(|&b| i64::from(b)).collect::<Vec<_>>()",
        },

        Type::Set(_) => "{0}.iter().cloned().collect::<Vec<_>>()",
        Type::Dict(..) => "{0}.keys().cloned().collect::<Vec<_>>()",
        _ => "{0}.to_vec()",
    };
    Contract::of(rust).gives(Gives::Shared)
}

/// Counts in source order or from the last item to the first.
fn range(first: &Type, back: bool, arity: usize) -> Contract {
    if first == &Type::BigInt {
        return crate::contracts::big_range(back, arity);
    }

    if matches!(first, Type::Sized(_)) {
        match arity {
            1 => return Contract::of("(i64::from({0})..).map(|n| crn::fit::<i32>(n, {line}))"),
            3 if back => return Contract::of("crn::range_back(i64::from({0}), i64::from({1}), i64::from({2}), {line}).map(|n| n as i32)"),
            3 => return Contract::of("crn::range(i64::from({0}), i64::from({1}), i64::from({2}), {line}).map(|n| n as i32)"),
            _ => {}
        }
    }

    Contract::of(match (back, arity) {
        (false, 2) => "({0}..{1})",
        (true, 2) => "({0}..{1}).rev()",
        (false, _) => "crn::range({0}, {1}, {2}, {line})",
        (true, _) => "crn::range_back({0}, {1}, {2}, {line})",
    })
}

/// A cursor over a text or a dictionary, or an iterator taking ownership of its source.
fn walk(first: &Type, back: bool) -> Contract {
    match first {
        Type::Str => {
            let rust = if back { "crn::chars({0}).rev()" } else { "crn::chars({0})" };
            Contract::of(rust).gives(Gives::Part(0))
        }
        Type::Rust(_) | Type::List(_) => Contract::of("{0}.into_iter()").uses(&[Use::Take]),
        _ if back => Contract::of("{0}.walk_back()"),
        _ => Contract::of("{0}.walk()"),
    }
}

/// A producer can run user code on every step, including the one that ends the walk.
fn next(fails: bool, item: Option<&Shape>, first: &Type, gives: &Type) -> Contract {
    let lends = matches!(item, Some(Shape::TypeRef(..)))
        && gives.bare().foreign().is_some_and(|ty| !ty.is_clone);
    let from = match (lends, first.yields_owned()) {
        (true, _) => Gives::Part(0),
        (_, true) => Gives::New,
        _ => Gives::Pointer,
    };

    let mut next = Contract::change("{next}", Moves::Nothing).gives(from);
    if matches!(first, Type::Iterator(_)) {
        next = next.runs(&[Runs::Calls]);
    }
    if fails {
        next.fails()
    } else {
        next
    }
}

/// An entry is selected while borrowed, then kept independently of the cursor.
fn entry(seen: Seen, source: &Type) -> Contract {
    let rust = match (source, seen) {
        (Type::Set(_), _) => "crn::unchanged({1}.next_of({0}), {line}).cloned()",
        (_, Seen::Keys) => "crn::unchanged({1}.next_of({0}), {line}).map(|(k, _)| k.clone())",
        (_, Seen::Values) => "crn::unchanged({1}.next_of({0}), {line}).map(|(_, v)| v.clone())",
        (_, Seen::Pairs) => {
            "crn::unchanged({1}.next_of({0}), {line}).map(|(k, v)| (k.clone(), v.clone()))"
        }
    };
    Contract::change(rust, Moves::Nothing).gives(Gives::Pointer)
}
