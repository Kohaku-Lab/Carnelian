//! What the signs of the language do.

use crate::contracts::contract::{Contract, Gives, Runs, Use};
use crate::syntax::tree::Op;
use crate::types::{Size, Type};

/// An operator, by the type of what stands on its left, or `None` where the type has none.
pub fn of_operator(op: Op, left: &Type, gives: &Type) -> Option<Contract> {
    let rust = match (left, gives) {
        (Type::Set(_), _) => return of_sets(op),
        (Type::Dict(..), _) if op == Op::Either => return of_sets(op),
        (Type::Str, _) if op == Op::Add => return Some(appended("{0} + {1}")),
        (Type::Bytes, _) if op == Op::Add => return Some(appended("{join}")),
        (Type::List(_), _) if op == Op::Add => {
            return Some(appended("{join}").gives(Gives::Shared))
        }

        (Type::Str, _) if op == Op::Multiply => "{0}.repeat({1:times})",
        (Type::Bytes, _) if op == Op::Multiply => "{0}.repeat({1:times})",
        (Type::List(_), _) if op == Op::Multiply => return Some(joined("crn::repeat({0}, {1})")),

        (Type::Sized(Size::I32), Type::Sized(Size::I32)) if op == Op::Add => {
            "crn::fit::<i32>(i64::from({0}) + i64::from({1}), {line})"
        }
        (Type::Sized(Size::F32), Type::Sized(Size::F32)) if op == Op::Add => "{0} + {1}",
        (_, Type::Sized(Size::F32)) => single(op, left)?,
        (Type::Int, Type::Int) => of_ints(op)?,
        (Type::Int, _) if op == Op::Divide => "crn::divide_ints({0}, {1}, {line})",
        (Type::BigInt, _) => return of_bigints(op),
        (Type::Float | Type::Sized(_), _) => of_floats(op)?,
        _ => return None,
    };
    Some(Contract::of(rust))
}

/// The left operand of a concatenation can go straight into its result.
fn appended(rust: &'static str) -> Contract {
    Contract::of(rust).uses(&[Use::Reuse, Use::Look])
}

/// A new list with the same things in it.
fn joined(rust: &'static str) -> Contract {
    Contract::of(rust).gives(Gives::Shared)
}

/// The signs between two sets.
fn of_sets(op: Op) -> Option<Contract> {
    let rust = match op {
        Op::Either => "{0} | {1}",
        Op::Both => "{0} & {1}",
        Op::Subtract => "{0} - {1}",
        Op::Differ => "{0} ^ {1}",
        Op::Add | Op::Multiply | Op::Divide | Op::FloorDivide => return None,
        Op::Remainder | Op::Power | Op::Left | Op::Right => return None,
    };
    Some(joined(rust).runs(&[Runs::Hashes, Runs::Equals]))
}

/// The signs between ints. A result with no room stops the program.
fn of_ints(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Add => "(crn::int({0}) + {1}).at({line})",
        Op::Subtract => "(crn::int({0}) - {1}).at({line})",
        Op::Multiply => "(crn::int({0}) * {1}).at({line})",
        Op::FloorDivide => "(crn::int({0}) / {1}).at({line})",
        Op::Remainder => "(crn::int({0}) % {1}).at({line})",
        Op::Power => "crn::int({0}).pow({1}).at({line})",

        Op::Either => "(crn::int({0}) | {1}).at({line})",
        Op::Both => "(crn::int({0}) & {1}).at({line})",
        Op::Differ => "(crn::int({0}) ^ {1}).at({line})",
        Op::Left => "(crn::int({0}) << {1}).at({line})",
        Op::Right => "(crn::int({0}) >> {1}).at({line})",
        Op::Divide => return None,
    })
}

/// A single-precision operation, including the rounding before it can be used again.
fn single(op: Op, left: &Type) -> Option<&'static str> {
    Some(match op {
        Op::Add => "(({0}) as f32 + ({1}) as f32)",
        Op::Subtract => "(({0}) as f32 - ({1}) as f32)",
        Op::Multiply => "(({0}) as f32 * ({1}) as f32)",
        Op::Divide if *left == Type::BigInt => {
            "(crn::big_result(carnelian_std::bigint::divide({0}, {1}), {line}) as f32)"
        }
        Op::Divide if *left == Type::Int => "(crn::divide_ints({0}, {1}, {line}) as f32)",

        Op::Divide => "(crn::divide({0}, {1}, {line}) as f32)",
        Op::FloorDivide => "(crn::floor_divide({0}, {1}, {line}) as f32)",
        Op::Remainder => "(crn::remainder({0}, {1}, {line}) as f32)",
        Op::Power => "(crn::power({0}, {1}, {line}) as f32)",
        _ => return None,
    })
}

/// The signs between floats. Dividing by zero stops the program, as in Python.
fn of_floats(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Add => "{0} + {1}",
        Op::Subtract => "{0} - {1}",
        Op::Multiply => "{0} * {1}",
        Op::Divide => "crn::divide({0}, {1}, {line})",
        Op::FloorDivide => "crn::floor_divide({0}, {1}, {line})",
        Op::Remainder => "crn::remainder({0}, {1}, {line})",
        Op::Power => "crn::power({0}, {1}, {line})",
        Op::Either | Op::Both | Op::Differ | Op::Left | Op::Right => return None,
    })
}

/// The signs between ints of any size.
fn of_bigints(op: Op) -> Option<Contract> {
    let stops = |rust| Some(Contract::of(rust));
    match op {
        Op::Add => stops("{0} + {1}"),
        Op::Subtract => stops("{0} - {1}"),
        Op::Multiply => stops("{0} * {1}"),
        Op::Either => stops("{0} | {1}"),
        Op::Both => stops("{0} & {1}"),
        Op::Differ => stops("{0} ^ {1}"),

        Op::Divide => stops("crn::big_result(carnelian_std::bigint::divide({0}, {1}), {line})"),
        Op::FloorDivide => stops("crn::big_result(carnelian_std::bigint::floor({0}, {1}), {line})"),
        Op::Remainder => {
            stops("crn::big_result(carnelian_std::bigint::remainder({0}, {1}), {line})")
        }
        Op::Power => stops("crn::big_result(carnelian_std::bigint::power({0}, {1}), {line})"),
        Op::Left => stops("crn::big_result(carnelian_std::bigint::left({0}, {1}), {line})"),
        Op::Right => stops("crn::big_result(carnelian_std::bigint::right({0}, {1}), {line})"),
    }
}
