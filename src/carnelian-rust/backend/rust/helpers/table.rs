//! Every helper: what it is called, and its Rust.

use crate::lower::forms::Helper;

/// A helper with its name in the module `crn`, and its Rust, in which `{FILE}` stands where the name
/// of the `.crn` file belongs.
type Row = (Helper, &'static str, &'static str);

/// All of them.
const TABLE: [Row; 69] = [
    (Helper::Abs, "abs", include_str!("sources/numbers/ints/abs.rs")),
    (Helper::BoolText, "bool_text", include_str!("sources/texts/writing/bool_text.rs")),
    (Helper::Chars, "chars", include_str!("sources/texts/parts/chars.rs")),
    (Helper::Close, "close", include_str!("sources/files/open/close.rs")),
    (Helper::Count, "count", include_str!("sources/numbers/ints/sizes/count.rs")),
    (Helper::Decode, "decode", include_str!("sources/bytes/decode.rs")),
    (Helper::Divide, "divide", include_str!("sources/numbers/floats/divide.rs")),
    (Helper::DivideInts, "divide_ints", include_str!("sources/numbers/ints/divide_ints.rs")),
    (Helper::Entry, "entry", include_str!("sources/dicts/entry.rs")),
    (Helper::EntryMut, "entry_mut", include_str!("sources/dicts/entry_mut.rs")),
    (Helper::Exact, "exact", include_str!("sources/numbers/floats/exact.rs")),
    (Helper::First, "first", include_str!("sources/lists/whole/first.rs")),
    (Helper::Hash, "hash", include_str!("sources/numbers/hashes/hash.rs")),
    (Helper::HashAll, "hash_all", include_str!("sources/numbers/hashes/hash_all.rs")),
    (Helper::HashOwn, "hash_own", include_str!("sources/numbers/hashes/hash_own.rs")),
    (Helper::Fit, "fit", include_str!("sources/numbers/ints/sizes/fit.rs")),
    (Helper::Fixed, "fixed", include_str!("sources/texts/writing/fixed.rs")),
    (Helper::FloatText, "float_text", include_str!("sources/texts/writing/float_text.rs")),
    (Helper::FloorDivide, "floor_divide", include_str!("sources/numbers/floats/floor_divide.rs")),
    (Helper::Grouped, "grouped", include_str!("sources/texts/writing/grouped.rs")),
    (Helper::Hex, "hex", include_str!("sources/bytes/hex.rs")),
    (Helper::Insert, "insert", include_str!("sources/lists/whole/insert.rs")),
    (Helper::Int, "int", include_str!("sources/numbers/ints/int.rs")),
    (Helper::IntBits, "int_bits", include_str!("sources/numbers/ints/int_bits.rs")),
    (Helper::IntDivide, "int_divide", include_str!("sources/numbers/ints/int_divide.rs")),
    (Helper::IntPower, "int_power", include_str!("sources/numbers/ints/int_power.rs")),
    (Helper::Item, "item", include_str!("sources/lists/parts/item.rs")),
    (Helper::ItemMut, "item_mut", include_str!("sources/lists/parts/item_mut.rs")),
    (Helper::Join, "join", include_str!("sources/lists/whole/join.rs")),
    (Helper::Lines, "lines", include_str!("sources/files/open/lines.rs")),
    (Helper::Nothing, "nothing", include_str!("sources/stops/nothing.rs")),
    (Helper::Open, "open", include_str!("sources/files/open/open.rs")),
    (Helper::OpenTo, "open_to", include_str!("sources/files/open/open_to.rs")),
    (Helper::Order, "order", include_str!("sources/lists/whole/order.rs")),
    (Helper::OrderAny, "order_any", include_str!("sources/lists/whole/order_any.rs")),
    (Helper::ParseError, "ParseError", include_str!("sources/texts/reading/parse_error.rs")),
    (Helper::ParseFloat, "parse_float", include_str!("sources/texts/reading/parse_float.rs")),
    (Helper::ParseInt, "parse_int", include_str!("sources/texts/reading/parse_int.rs")),
    (Helper::Pop, "pop", include_str!("sources/lists/whole/pop.rs")),
    (Helper::Power, "power", include_str!("sources/numbers/floats/power.rs")),
    (Helper::Range, "range", include_str!("sources/numbers/ints/range.rs")),
    (Helper::Read, "read", include_str!("sources/files/open/read.rs")),
    (Helper::ReadText, "read_text", include_str!("sources/files/read_text.rs")),
    (Helper::Remainder, "remainder", include_str!("sources/numbers/floats/remainder.rs")),
    (Helper::Remove, "remove", include_str!("sources/dicts/remove.rs")),
    (Helper::RemoveMember, "remove_member", include_str!("sources/sets/remove_member.rs")),
    (Helper::Repeat, "repeat", include_str!("sources/lists/whole/repeat.rs")),
    (Helper::Repr, "repr", include_str!("sources/texts/writing/repr.rs")),
    (Helper::ReprDict, "repr", include_str!("sources/texts/writing/collections/dict.rs")),
    (Helper::ReprSet, "repr", include_str!("sources/texts/writing/collections/set.rs")),
    (Helper::ReprSized, "repr", include_str!("sources/texts/writing/repr_sized.rs")),
    (Helper::ReprTuple, "repr", include_str!("sources/texts/writing/collections/tuple.rs")),
    (Helper::Round, "round", include_str!("sources/numbers/floats/round.rs")),
    (Helper::Shown, "Shown", include_str!("sources/texts/writing/shown.rs")),
    (Helper::Slice, "slice", include_str!("sources/lists/parts/slice.rs")),
    (Helper::SliceMut, "slice_mut", include_str!("sources/lists/parts/slice_mut.rs")),
    (Helper::SortByKeys, "sort_by_keys", include_str!("sources/lists/whole/sort_by_keys.rs")),
    (Helper::Split, "split", include_str!("sources/texts/parts/split.rs")),
    (Helper::SplitSpace, "split_space", include_str!("sources/texts/parts/split_space.rs")),
    (Helper::Stop, "stop", include_str!("sources/stops/stop.rs")),
    (Helper::Strip, "strip", include_str!("sources/texts/parts/strip.rs")),
    (Helper::Sum, "sum", include_str!("sources/numbers/ints/sum.rs")),
    (Helper::SumFloats, "sum_floats", include_str!("sources/numbers/floats/sum_floats.rs")),
    (Helper::Swap, "swap", include_str!("sources/lists/parts/swap.rs")),
    (Helper::ToBytes, "to_bytes", include_str!("sources/bytes/to_bytes.rs")),
    (Helper::Whole, "whole", include_str!("sources/numbers/floats/whole.rs")),
    (Helper::Write, "write", include_str!("sources/files/open/write.rs")),
    (Helper::WriteText, "write_text", include_str!("sources/files/write_text.rs")),
    (Helper::Zeros, "zeros", include_str!("sources/texts/writing/zeros.rs")),
];

/// The row of a helper.
pub fn row(helper: Helper) -> Row {
    match TABLE.iter().find(|(one, ..)| *one == helper) {
        Some(row) => *row,
        None => unreachable!("every helper has a row"),
    }
}
