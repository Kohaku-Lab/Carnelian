// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub age: i64,
}

impl Member {
    pub fn new(name: String, age: i64) -> Self {
        Self { name, age }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub members: Vec<Member>,
}

impl Team {
    pub fn new(members: Vec<Member>) -> Self {
        Self { members }
    }
}

pub fn source_changes() -> Vec<i64> {
    let mut rows = vec![vec![2], vec![1]];
    let mut before = Vec::new();
    for row in &rows {
        before.push(row.clone());
    }
    let mut keys = Vec::new();
    for row in rows.iter() {
        keys.push(*crn::item(row, 0, 13));
    }
    crn::sort_by_keys(&mut rows, keys, |&a, &b| a.cmp(&b));
    crn::item(&before, 0, 14).clone()
}

pub fn source_is_replaced() -> Vec<i64> {
    let mut rows = vec![vec![2], vec![1]];
    let mut before = Vec::new();
    for row in rows {
        before.push(row);
    }
    rows = vec![vec![3]];
    vec![*crn::item(crn::item(&before, 0, 21), 0, 21), *crn::item(crn::item(&rows, 0, 21), 0, 21)]
}

pub fn size(members: &[Member]) -> i64 {
    members.len() as i64
}

pub fn passed(team: &Team) -> i64 {
    let mut members = Vec::new();
    for m in &team.members {
        members.push(m.clone());
    }
    (crn::int(size(&members)) + size(&({
        let mut out = Vec::new();
        for m in members {
            out.push(m);
        }
        out
    }))).at(30)
}

pub fn nested(teams: &[Team]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for t in teams {
        out.push({
            let mut out = Vec::new();
            for m in &t.members {
                out.push(m.name.clone());
            }
            out
        });
    }
    out
}

pub fn part_of_a_view(team: &Team) -> Vec<String> {
    let mut members = Vec::new();
    for m in &team.members {
        members.push(m);
    }
    let mut names = Vec::new();
    for &m in crn::slice(&members, 1, i64::MAX) {
        names.push(&m.name);
    }
    members.sort_by(|&a, &b| a.age.cmp(&b.age));
    let mut out = Vec::new();
    for &name in &names {
        out.push(name.clone());
    }
    out
}

pub fn taken_names(out: &[i64], b: i64) -> Vec<i64> {
    let a = 2;
    let mut own = Vec::new();
    for &out in out {
        own.push(out);
    }
    let mut keys = Vec::new();
    for &out in own.iter() {
        keys.push((crn::int(out) * a - b).at(47));
    }
    crn::sort_by_keys(&mut own, keys, |&a_, &b_| a_.cmp(&b_));
    let mut out_ = Vec::new();
    for &x in &own {
        out_.push((crn::int(x) + a).at(48));
    }
    out_
}

pub fn used_twice(name: &str) -> Vec<Member> {
    let first = Member::new(name.to_owned(), 1);
    vec![first.clone(), first.clone(), Member::new(name.to_owned(), first.age)]
}

mod crn {
    /// A number while it is being calculated, or why there is none.
    pub struct Int(Result<i64, &'static str>);

    /// Begins a calculation.
    pub fn int(number: i64) -> Int {
        Int(Ok(number))
    }

    /// Why a calculation gives nothing.
    const TOO_LARGE: &str = "the result does not fit into int";

    impl Int {
        /// The result, or a stop that names the line.
        pub fn at(self, line: u32) -> i64 {
            match self.0 {
                Ok(number) => number,
                Err(why) => panic!("main.crn:{line}: {why}"),
            }
        }
    }

    macro_rules! steps {
        ($($name:ident $step:ident $with:expr;)*) => {$(
            impl std::ops::$name<Int> for Int {
                type Output = Int;

                fn $step(self, other: Int) -> Int {
                    Int(self.0.and_then(|a| other.0.and_then(|b| $with(a, b))))
                }
            }

            impl std::ops::$name<i64> for Int {
                type Output = Int;

                fn $step(self, other: i64) -> Int {
                    Int(self.0.and_then(|a| $with(a, other)))
                }
            }
        )*};
    }

    steps! {
        Add add |a: i64, b| a.checked_add(b).ok_or(TOO_LARGE);
        Sub sub |a: i64, b| a.checked_sub(b).ok_or(TOO_LARGE);
        Mul mul |a: i64, b| a.checked_mul(b).ok_or("the result does not fit into int; use bigint(a) * b");
    }

    impl std::ops::Neg for Int {
        type Output = Int;

        fn neg(self) -> Int {
            Int(self.0.and_then(|number| number.checked_neg().ok_or(TOO_LARGE)))
        }
    }

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    pub fn item<T>(all: &[T], at: i64, line: u32) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("main.crn:{line}: there is no item {at} in a list of {}", all.len()),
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

    /// Puts a list in the order of its keys. Items with equal keys stay as they were.
    pub fn sort_by_keys<T, K>(
        all: &mut Vec<T>,
        keys: Vec<K>,
        order: impl Fn(&K, &K) -> std::cmp::Ordering,
    ) {
        let mut pairs: Vec<(K, T)> = keys.into_iter().zip(all.drain(..)).collect();
        pairs.sort_by(|a, b| order(&a.0, &b.0));
        all.extend(pairs.into_iter().map(|pair| pair.1));
    }
}
