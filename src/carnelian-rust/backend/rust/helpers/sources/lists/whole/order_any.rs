//! The order of two values of a type that has one.

/// Compares two values, of which neither may be NaN.
pub fn order_any<T: PartialOrd>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
    match left.partial_cmp(right) {
        Some(order) => order,
        None => panic!("{FILE}:{line}: NaN has no place in an order"),
    }
}
