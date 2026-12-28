//! Ints that are divided.

/// `a / b`, rounded down.
fn whole_part(a: i64, b: i64) -> Result<i64, &'static str> {
    if b == 0 {
        return Err("division by zero");
    }
    let whole = a.checked_div(b).ok_or(TOO_LARGE)?;
    Ok(if a % b != 0 && (a < 0) != (b < 0) { whole - 1 } else { whole })
}

/// What is left of `a` after that, which has the sign of `b`.
fn rest(a: i64, b: i64) -> Result<i64, &'static str> {
    if b == 0 {
        return Err("division by zero");
    }
    let rest = a.wrapping_rem(b);
    Ok(if rest != 0 && (rest < 0) != (b < 0) { rest + b } else { rest })
}

steps! {
    Div div whole_part;
    Rem rem rest;
}
