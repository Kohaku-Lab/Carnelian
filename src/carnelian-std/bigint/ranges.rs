//! Lazy integer sequences, without a machine-word count or an allocation per small step.

use super::BigInt;

/// A byte sequence if every element is in range.
pub fn bytes(numbers: &[BigInt]) -> Result<Vec<u8>, &'static str> {
    let byte = |n: &BigInt| n.small().and_then(|n| u8::try_from(n).ok()).ok_or("not a byte");
    numbers.iter().map(byte).collect()
}

/// The numbers starting at `from`, for `enumerate`.
pub fn count(from: &BigInt) -> impl Iterator<Item = BigInt> + 'static {
    std::iter::successors(Some(from.clone()), |n| Some(n + 1))
}

/// The integers from `from` up to but not including `to`, in reverse order.
pub fn reverse(from: &BigInt, to: &BigInt) -> impl Iterator<Item = BigInt> + 'static {
    let mut n = to.clone();
    let start = from.clone();
    std::iter::from_fn(move || {
        if n <= start {
            return None;
        }
        n = &n - 1;
        Some(n.clone())
    })
}

/// The exact length, computed without taking a step or narrowing an endpoint.
pub fn length(from: &BigInt, to: &BigInt, step: &BigInt) -> Result<BigInt, &'static str> {
    let zero = BigInt::from(0);
    if step == &zero {
        return Err("the step of a range cannot be zero");
    }
    let distance = if step > &zero { to - from } else { from - to };
    if distance <= zero {
        return Ok(zero);
    }
    let last = super::floor(&(&distance - 1), &super::absolute(step))?;
    Ok(&last + 1)
}

/// Membership needs no iteration, even when the range has more than a machine word of items.
pub fn in_range(
    n: &BigInt,
    from: &BigInt,
    to: &BigInt,
    step: &BigInt,
) -> Result<bool, &'static str> {
    let zero = BigInt::from(0);
    if step == &zero {
        return Err("the step of a range cannot be zero");
    }
    let inside = if step > &zero { from <= n && n < to } else { to < n && n <= from };
    Ok(inside && super::remainder(&(n - from), step)? == zero)
}

/// A backwards range starting on the last reachable point, without saving the intervening items.
pub fn range_back(
    from: &BigInt,
    to: &BigInt,
    step: &BigInt,
) -> Result<impl Iterator<Item = BigInt> + 'static, &'static str> {
    let count = length(from, to, step)?;
    let last = from + &(&(&count - 1) * step);
    range(&last, &(from - step), &(-step))
}

/// The numbers reached by a nonzero signed step before the exclusive endpoint.
pub fn range(
    from: &BigInt,
    to: &BigInt,
    step: &BigInt,
) -> Result<impl Iterator<Item = BigInt> + 'static, &'static str> {
    if step == &BigInt::from(0) {
        return Err("the step of a range cannot be zero");
    }
    let backwards = step < &BigInt::from(0);
    let (mut n, end, by) = (from.clone(), to.clone(), step.clone());

    Ok(std::iter::from_fn(move || {
        let past = if backwards { n <= end } else { n >= end };
        if past {
            return None;
        }
        let next = &n + &by;
        Some(std::mem::replace(&mut n, next))
    }))
}
