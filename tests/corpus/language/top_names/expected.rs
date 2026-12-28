// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub name: String,
    pub score: f64,
    pub active: bool,
}

impl User {
    pub fn new(name: String, score: f64, active: bool) -> Self {
        Self { name, score, active }
    }
}

pub fn top_names(users: &[User], limit: i64) -> Vec<String> {
    let mut active = Vec::new();
    for u in users {
        if u.active {
            active.push(u);
        }
    }
    active.sort_by(|&a, &b| crn::order(b.score, a.score, 9));
    let mut out = Vec::new();
    for &u in crn::slice(&active, 0, limit) {
        out.push(u.name.clone());
    }
    out
}

mod crn {
    /// The order of two floats, or a stop that names the line when one is NaN.
    pub fn order(a: f64, b: f64, line: u32) -> std::cmp::Ordering {
        match a.partial_cmp(&b) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
        }
    }

    /// The items from `from` up to `to`, each counted from the end when it is negative.
    pub fn slice<T>(all: &[T], from: i64, to: i64) -> &[T] {
        let len = all.len() as i64;
        let place = |at: i64| {
            let at = if at < 0 { at + len } else { at };
            at.clamp(0, len) as usize
        };

        all.get(place(from)..place(to)).unwrap_or(&[])
    }
}
