// Made by Carnelian from main.crn. Change that file, not this one.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub name: String,
    pub members: Vec<Member>,
}

impl Team {
    pub fn new(name: String, members: Vec<Member>) -> Self {
        Self { name, members }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub age: i64,
    _notes: Vec<String>,
}

impl Member {
    pub fn new(name: String, age: i64) -> Self {
        Self { name, age, _notes: Vec::<String>::new() }
    }
}

pub fn ages(team: &Team) -> Vec<i64> {
    let mut ages = Vec::new();
    for m in &team.members {
        ages.push(m.age);
    }
    ages.sort_by(|&a, &b| a.cmp(&b));
    ages
}

pub fn by_name(teams: &[Team], reverse: bool) -> Vec<Member> {
    let mut first = Vec::new();
    for m in &crn::item(teams, 0, 20).members {
        first.push(m.clone());
    }
    first.sort_by(|a, b| if reverse { b.name.cmp(&a.name) } else { a.name.cmp(&b.name) });
    first
}

pub fn names(team: &Team) -> Vec<String> {
    let mut all = Vec::new();
    for m in &team.members {
        all.push(&m.name);
    }
    all.sort_by(|&a, &b| a.cmp(b));
    let mut last = Vec::new();
    for &name in crn::slice(&all, -2, i64::MAX) {
        last.push(name);
    }
    last.sort_by(|&a, &b| b.cmp(a));
    let mut out = Vec::new();
    for &name in &last {
        out.push(name.clone());
    }
    out
}

pub fn pairs(numbers: &[i64]) -> Vec<Vec<i64>> {
    let mut out = Vec::new();
    for &n in numbers {
        if true {
            out.push(vec![n, (-crn::int(n) * 2).at(34), numbers.len() as i64]);
        }
    }
    out
}

pub fn flat(rows: &[Vec<i64>]) -> Vec<i64> {
    let mut own = Vec::new();
    for row in rows {
        own.push(row);
    }
    let mut keys = Vec::new();
    for &row in own.iter() {
        keys.push((crn::int(*crn::item(row, 0, 39)) - *crn::item(row, -1, 39)).at(39));
    }
    crn::sort_by_keys(&mut own, keys, |&a, &b| a.cmp(&b));
    (*crn::item(&own, 0, 40)).clone()
}

pub fn again(numbers: &[i64]) -> Vec<i64> {
    let mut numbers = {
        let mut out = Vec::new();
        for &n in numbers {
            out.push((crn::int(n) + 1).at(44));
        }
        out
    };
    numbers = {
        let mut out = Vec::new();
        for &n in crn::slice(&numbers, 1, i64::MAX) {
            out.push((crn::int(n) * 2).at(45));
        }
        out
    };
    let mut zeros = Vec::new();
    for _ in &numbers {
        zeros.push(0);
    }
    let mut count = zeros.len() as i64;
    count = (crn::int(count) + "名字".chars().count() as i64).at(48);
    numbers.sort_by(|_, _| 1_i64.cmp(&1));
    let mut out = Vec::new();
    for &n in &numbers {
        out.push((crn::int(n) + count).at(50));
    }
    out
}

pub fn team() -> Team {
    let young = Vec::<Member>::new();
    let members = vec![Member::new("b".to_owned(), 2), Member { name: "a".to_owned(), age: 1, _notes: vec!["x".to_owned(), "y\"".to_owned()] }];
    let _ = young.len() as i64;
    Team::new("t".to_owned(), members)
}

pub fn mean(a: f64, b: i64) -> f64 {
    let half = 0.5;
    (a + b as f64) * half - 1.0
}

pub fn same(xs: &[i64]) -> Vec<i64> {
    xs.to_vec()
}

pub fn item(numbers: &[i64], at: i64) -> i64 {
    *crn::item(numbers, at, 71)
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
