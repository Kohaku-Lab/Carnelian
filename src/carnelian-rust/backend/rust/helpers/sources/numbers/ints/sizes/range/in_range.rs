//! Direct membership in a signed range.

/// Checks bounds and alignment without subtracting in the type of either endpoint.
pub fn in_range(n: i128, start: i128, stop: i128, step: i128, line: u32) -> bool {
    if step == 0 {
        panic!("{FILE}:{line}: with steps of 0 this never ends");
    }
    let inside = if step > 0 { start <= n && n < stop } else { stop < n && n <= start };
    inside && (n - start) % step == 0
}
