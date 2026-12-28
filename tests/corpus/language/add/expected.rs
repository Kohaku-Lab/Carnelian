// Made by Carnelian from main.crn. Change that file, not this one.

pub fn add(a: i64, b: i64) -> i64 {
    crn::fits(a.checked_add(b), 2)
}

pub fn area(width: i64, height: i64) -> i64 {
    crn::fits(crn::fits(_twice(width).checked_mul(crn::fits(height.checked_sub(1), 7)), 7).checked_add(add(crn::fits(width.checked_neg(), 7), 3)), 7)
}

fn _twice(r#type: i64) -> i64 {
    crn::fits(r#type.checked_mul(2), 11)
}

pub fn nothing(count: i64) {
    add(count, 1);
}

pub fn lowest() -> i64 {
    -9223372036854775808
}

mod crn {
    /// The number, or a stop that names the line where it does not fit.
    pub fn fits(number: Option<i64>, line: u32) -> i64 {
        match number {
            Some(number) => number,
            None => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }
}
