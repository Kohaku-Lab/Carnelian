//! What the functions of the language do.

use crate::contracts::contract::{Contract, Gives, Runs, Use};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

/// A function that `steps` writes as steps of its own, such as a way through something.
fn in_steps(gives: Gives) -> Contract {
    Contract::of("").gives(gives)
}

/// A function of the language, by the type of its first argument. Every function has a row.
pub fn of_function(function: Function, first: &Type, arity: usize, gives: &Type) -> Contract {
    match function {
        Function::Print | Function::PrintWith(_) => Contract::of("{print}").runs(&[Runs::Shows]),
        Function::Str => Contract::of("{0:shown}").runs(&[Runs::Shows]),
        Function::Repr => Contract::of("{0:repr}").runs(&[Runs::Shows]),
        Function::Hash => Contract::of("{0:hash}").runs(&[Runs::Hashes]),
        Function::Bool => Contract::of("{0:truth}").runs(&[Runs::Shows]),
        Function::Len => of_len(first, arity),
        Function::InRange { big } => in_range(big),

        Function::Clone => of_clone(first),
        Function::CloneRound => of_round(first),
        Function::CloneKind => {
            Contract::of("carnelian_std::Apart::apart({&0})").gives(Gives::Pointer)
        }
        Function::IsInstance => Contract::of("{0:is}"),

        Function::Round if *first == Type::Float && *gives == Type::BigInt => Contract::of(
            "crn::big_result(carnelian_std::bigint::number(f64::round_ties_even({0})), {line})",
        ),
        Function::Abs | Function::Round | Function::Sum | Function::Divmod | Function::Pow => {
            of_numbers(function, first, arity)
        }
        Function::Int | Function::Float if *first == Type::Str => parse(function, arity, gives),
        Function::Int | Function::Float | Function::BigInt => made_number(function, first),

        Function::Ord if *first == Type::Bytes => Contract::of("crn::ord_byte({0}, {line})"),
        Function::Ord => Contract::of("crn::ord({0}, {line})"),
        Function::Chr => Contract::of("crn::chr({0}, {line})"),
        Function::Bytes => bytes(first),

        Function::Min | Function::Max => of_best(arity),
        Function::Dict if matches!(first, Type::Dict(..)) => {
            Contract::of("{0}.clone()").gives(Gives::Shared)
        }

        Function::List | Function::Set | Function::Dict => in_steps(Gives::Shared),
        Function::FromKeys => in_steps(Gives::Shared),
        Function::Sorted => in_steps(Gives::Shared).runs(&[Runs::Orders, Runs::Calls]),
        Function::All | Function::Any => in_steps(Gives::Value).runs(&[Runs::Shows]),
        Function::Base(_) | Function::Range => in_steps(Gives::Value),
        Function::Enumerate | Function::Reversed | Function::Zip => in_steps(Gives::Part(0)),
        Function::Filter => in_steps(Gives::Part(1)).runs(&[Runs::Calls]),
        Function::Map => in_steps(Gives::Shared).runs(&[Runs::Calls]),

        Function::Input => Contract::of("crn::input({0:shown})").fails(),
        Function::ReadText => Contract::of("crn::read_text({0})").fails(),
        Function::ReadBytes => Contract::of("std::fs::read({0})").fails(),
        Function::WriteText => written("crn::write_text({0}, {1})"),
        Function::WriteBytes => written("std::fs::write({0}, {1})"),
    }
}

/// Arbitrary precision progressions stay lazy in both directions.
pub fn big_range(back: bool, arity: usize) -> Contract {
    Contract::of(match (back, arity) {
        (_, 1) => "carnelian_std::bigint::count({0})",
        (true, 2) => "carnelian_std::bigint::reverse({0}, {1})",
        (true, _) => "crn::big_result(carnelian_std::bigint::range_back({0}, {1}, {2}), {line})",
        (_, 2) => "crn::big_result(carnelian_std::bigint::range({0}, {1}, &1.into()), {line})",
        _ => "crn::big_result(carnelian_std::bigint::range({0}, {1}, {2}), {line})",
    })
}

/// A range membership test fits the distance even across both signed extremes.
fn in_range(big: bool) -> Contract {
    Contract::of(if big {
        "crn::big_result(carnelian_std::bigint::in_range({0}, {1}, {2}, {3}), {line})"
    } else {
        "crn::in_range({0} as i128, {1} as i128, {2} as i128, {3} as i128, {line})"
    })
}

/// A parsed number has the requested width even inside a success or failure handler.
fn parse(function: Function, arity: usize, gives: &Type) -> Contract {
    let rust = match (function, arity, gives) {
        (Function::Float, _, Type::Sized(Size::F32)) => "crn::parse_single({0})",
        (Function::Float, _, _) => "crn::parse_float({0})",
        (_, 2, Type::BigInt) => "crn::parse_radix({0}, {1})",
        (_, 2, Type::Sized(Size::I32)) => "crn::parse_small(crn::parse_base({0}, {1}))",
        (_, 2, _) => "crn::parse_base({0}, {1})",
        (_, _, Type::Sized(Size::I32)) => "crn::parse_small(crn::parse_int({0}))",
        _ => "crn::parse_int({0})",
    };
    Contract::of(rust).fails()
}

/// A sequence of numbers as bytes.
fn bytes(first: &Type) -> Contract {
    match first {
        Type::Bytes => Contract::of("{0}.to_vec()"),
        Type::List(item) if **item == Type::Sized(Size::U8) => Contract::of("{0}.to_vec()"),
        Type::List(item) if **item == Type::BigInt => {
            Contract::of("crn::big_result(carnelian_std::bigint::bytes({0}), {line})")
        }
        _ => Contract::of("crn::to_bytes({0}, {line})"),
    }
}

/// Something that goes into a file.
fn written(rust: &'static str) -> Contract {
    Contract::of(rust).gives(Gives::Nothing).fails()
}

/// `len(x)`. A text counts its characters, and a class says it itself.
fn of_len(of: &Type, arity: usize) -> Contract {
    Contract::of(match (of, arity) {
        (Type::Str, _) => "({0}.chars().count() as i64)",
        (Type::Tuple(_), _) => "({&0}, {1}).1",
        (Type::BigInt, 3) => {
            "crn::big_result(carnelian_std::bigint::length({0}, {1}, {2}), {line})"
        }
        (Type::Int | Type::Sized(_), 3) => "crn::range_length({0}, {1}, {2}, {line})",

        (Type::BigInt, _) => "crn::valid_length({0}.clone(), {line})",
        (Type::Int | Type::Sized(_), _) => "crn::valid_length({0}, {line})",
        _ => "({0}.len() as i64)",
    })
}

/// `min` and `max`: the first of the items, or of the arguments, that no other goes before.
fn of_best(arity: usize) -> Contract {
    let best = Contract::of("crn::first({candidates}, {line}, {order}).clone()")
        .uses(if arity == 1 { &[Use::Look] } else { &[Use::Keep] })
        .gives(Gives::Pointer);
    best.runs(&[Runs::Orders])
}

/// A function of numbers that gives a number.
fn of_numbers(function: Function, first: &Type, arity: usize) -> Contract {
    let item = match first {
        Type::List(item) => item,
        one => one,
    };

    Contract::of(match (function, item) {
        (Function::Abs, Type::Int) => "crn::abs({0}, {line})",
        (Function::Abs, Type::BigInt) => "carnelian_std::bigint::absolute({0})",
        (Function::Abs, _) => "f64::abs({0})",

        (Function::Round, Type::BigInt) if arity == 2 => "carnelian_std::bigint::round({0}, {1})",
        (Function::Round, Type::Int) if arity == 2 => "crn::round_int({0}, {1}, {line})",
        (Function::Round, Type::Float) if arity == 2 => "crn::round_float({0}, {1}, {line})",
        (Function::Round, Type::Int | Type::BigInt) => "{0}",
        (Function::Round, _) => "crn::round({0}, {line})",

        (Function::Pow, Type::BigInt) if arity == 3 => {
            "crn::big_result(carnelian_std::bigint::power_mod({0}, {1}, {2}), {line})"
        }
        (Function::Pow, Type::Int) if arity == 3 => "crn::power_mod({0}, {1}, {2}, {line})",
        (Function::Sum, Type::Int) => "crn::sum({0}, {line})",
        (Function::Sum, Type::BigInt) => "{0}.iter().sum::<carnelian_std::bigint::BigInt>()",
        (Function::Sum, _) => "crn::sum_floats({0})",
        _ => "",
    })
}

/// `int(x)`, `float(x)` and `bigint(x)`. A text may hold no number.
fn made_number(function: Function, from: &Type) -> Contract {
    match (function, from) {
        (Function::Int, Type::Int) | (Function::Float, Type::Float) => Contract::of("{0}"),
        (Function::BigInt, Type::BigInt) => Contract::of("{0}.clone()"),

        (Function::Int, Type::Bool) => Contract::of("i64::from({0})"),
        (Function::Int, Type::Float) => Contract::of("crn::whole({0}, {line})"),
        (Function::Int, Type::BigInt) => {
            Contract::of("crn::big_result(carnelian_std::bigint::integer({0}), {line})")
        }
        (Function::Int, _) => Contract::of("crn::parse_int({0})").fails(),

        (Function::Float, Type::Int) => Contract::of("({0} as f64)"),
        (Function::Float, Type::Bool) => Contract::of("f64::from({0})"),
        (Function::Float, Type::BigInt) => {
            Contract::of("crn::big_result(carnelian_std::bigint::float({0}), {line})")
        }
        (Function::Float, _) => Contract::of("crn::parse_float({0})").fails(),

        (_, Type::Float) => {
            Contract::of("crn::big_result(carnelian_std::bigint::number({0}), {line})")
        }
        (_, Type::Sized(size)) if !size.is_float() => {
            Contract::of("carnelian_std::bigint::BigInt::from({0} as i128)")
        }
        (_, Type::Int | Type::Bool) => Contract::of("carnelian_std::bigint::BigInt::from({0})"),
        _ => Contract::of("crn::parse_bigint({0})").fails(),
    }
}

/// The same for something that may be in itself, and so has to be behind its pointer first.
fn of_round(first: &Type) -> Contract {
    let rust = match first {
        Type::Class(name, _) if !name.is_error => "carnelian_std::Copies::behind::<{stored}>({0})",
        _ => "carnelian_std::Apart::apart({&0})",
    };
    Contract::of(rust).gives(Gives::Pointer)
}

/// A copy of something and of all that it holds.
fn of_clone(first: &Type) -> Contract {
    match first {
        Type::Any(..) => Contract::of("carnelian_std::Apart::apart({&0})").gives(Gives::Pointer),
        Type::List(_) => Contract::of("carnelian_std::Copies::of_all({0})").gives(Gives::New),

        Type::Str => Contract::of("{0}.to_owned()"),
        Type::Bytes => Contract::of("{0}.to_vec()"),
        Type::Rust(_) => Contract::of("{0}.clone()").gives(Gives::New),
        first if first.is_plain() => Contract::of("{0}"),
        // What may be missing is behind its own pointer in the copy, too.
        Type::Maybe(_) => Contract::of("carnelian_std::Apart::apart({0})").gives(Gives::Pointer),
        _ => Contract::of("carnelian_std::Apart::apart({0})").gives(Gives::New),
    }
}
