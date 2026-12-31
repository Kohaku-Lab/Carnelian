// Made by Carnelian from main.crn. Change that file, not this one.

#[allow(unused_imports)]
use carnelian_std::own::At as _;

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Team {
    pub name: String,
    pub members: Vec<MemberRef>,
}

pub type TeamRef = crn::OwnRef<Team>;

impl Team {
    pub fn new(name: String, members: Vec<MemberRef>) -> Self {
        Self { name, members }
    }
}

impl TeamRef {
    pub fn new(name: String, members: Vec<MemberRef>) -> Self {
        Team::new(name, members).into()
    }
}

impl carnelian_std::Apart for Team {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            name: carnelian_std::Apart::apart_in(&self.name, copies),
            members: carnelian_std::Apart::apart_in(&self.members, copies),
        }
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Member {
    pub name: String,
    pub age: i64,
    _notes: Vec<String>,
}

pub type MemberRef = crn::OwnRef<Member>;

impl Member {
    pub fn new(name: String, age: i64) -> Self {
        Self { name, age, _notes: Vec::new() }
    }
    pub(crate) fn __from_fields(name: String, age: i64, _notes: Vec<String>) -> Self {
        Self { name, age, _notes }
    }
}

impl MemberRef {
    pub fn new(name: String, age: i64) -> Self {
        Member::new(name, age).into()
    }
    pub(crate) fn __from_fields(name: String, age: i64, _notes: Vec<String>) -> Self {
        Self::from(Member { name, age, _notes })
    }
}

impl carnelian_std::Apart for Member {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            name: carnelian_std::Apart::apart_in(&self.name, copies),
            age: carnelian_std::Apart::apart_in(&self.age, copies),
            _notes: carnelian_std::Apart::apart_in(&self._notes, copies),
        }
    }
}

pub fn ages(team: &TeamRef) -> Vec<i64> {
    let mut ages: Vec<i64> = team.borrow().members.iter().map(|m| m.borrow().age).collect();
    ages.sort();
    ages
}

pub fn by_name(teams: &[TeamRef], reverse: bool) -> Vec<MemberRef> {
    let mut first: Vec<MemberRef> = Vec::new();
    for m in crn::item(teams, 0, 20).borrow().members.iter() {
        first.push(m.clone());
    }
    crn::sort_by_key(&mut first, |m| m.borrow().name.clone(), |left, right| if reverse { crn::order_any(right, left, 21) } else { crn::order_any(left, right, 21) });
    first
}

pub fn names(team: &TeamRef) -> Vec<String> {
    let mut all: Vec<String> = team.borrow().members.iter().map(|m| m.borrow().name.clone()).collect();
    all.sort();
    let mut last: Vec<String> = crn::slice(&all, -2, i64::MAX).to_vec();
    last.sort_by(|a, b| crn::order_any(b, a, 29));
    last
}

pub fn pairs(numbers: &[i64]) -> Vec<Vec<i64>> {
    numbers.iter().copied().map(|n| {
        let t11: i64 = (-crn::int(n)).at(34);
        vec![n, (crn::int(t11) * 2_i64).at(34), numbers.len() as i64]
    }).collect()
}

pub fn flat(rows: &[Vec<i64>]) -> Vec<i64> {
    let mut own: Vec<crn::Shared<Vec<i64>>> = rows.iter().map(|row| crn::shared(carnelian_std::Copies::of_all(row))).collect();
    let t14: Vec<i64> = own.iter().map(|row| {
        let t22: i64 = *crn::item(&*row.borrow(), 0, 39);
        let t24: i64 = *crn::item(&*row.borrow(), -1, 39);
        (crn::int(t22) - t24).at(39)
    }).collect();
    crn::sort_by_keys(&mut own, t14, std::cmp::Ord::cmp);
    crn::take_shared(crn::pop(&mut own, 0_i64, 40), 40)
}

pub fn again(numbers: &[i64]) -> Vec<i64> {
    let mut numbers: Vec<i64> = numbers.iter().copied().map(|n| (crn::int(n) + 1_i64).at(44)).collect();
    numbers = crn::slice(&numbers, 1, i64::MAX).iter().copied().map(|n| (crn::int(n) * 2_i64).at(45)).collect();
    let zeros: Vec<i64> = numbers.iter().copied().map(|_| 0_i64).collect();
    let mut count: i64 = zeros.len() as i64;
    count = (crn::int(count) + ("名字".chars().count() as i64)).at(48);
    let t46: Vec<i64> = numbers.iter().copied().map(|_| 1_i64).collect();
    crn::sort_by_keys(&mut numbers, t46, std::cmp::Ord::cmp);
    numbers.iter().copied().map(|n| (crn::int(n) + count).at(50)).collect()
}

pub fn team() -> TeamRef {
    let young: Vec<MemberRef> = Vec::new();
    let t5: Vec<String> = Vec::new();
    let t7: Member = Member::__from_fields("b".to_owned(), 2_i64, t5);
    let t14: Member = Member::__from_fields("a".to_owned(), 1_i64, vec!["x".to_owned(), "y\"".to_owned()]);
    let members: Vec<MemberRef> = vec![MemberRef::from(t7), MemberRef::from(t14)];
    let _t16: i64 = young.len() as i64;
    TeamRef::from(Team::new("t".to_owned(), members))
}

pub fn mean(a: f64, b: i64) -> f64 {
    let half: f64 = 0.5;
    ((a + (b as f64)) * half) - 1_f64
}

pub fn same(xs: Vec<i64>) -> Vec<i64> {
    let xs: Vec<i64> = xs;
    let ys: Vec<i64> = xs;
    ys
}

pub fn item(numbers: &[i64], at: i64) -> i64 {
    *crn::item(numbers, at, 71)
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives what an object holds, if this is its only name.
    pub fn alone<T>(one: Shared<T>) -> Option<T> {
        std::rc::Rc::into_inner(one).map(std::cell::RefCell::into_inner)
    }

    pub use carnelian_std::own::plain as own;

    use carnelian_std::own::At as _;

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct OwnRef<T>(pub(super) own::Shared<T>);

    impl<T> Clone for OwnRef<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for OwnRef<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            own::place(&self.0) == own::place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for OwnRef<T> {
        type Target = own::Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for OwnRef<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(own::shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for OwnRef<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

    impl<T> carnelian_std::own::At<T> for OwnRef<T> {
        /// The data to read.
        fn borrow(&self) -> carnelian_std::own::Looking<'_, T> {
            carnelian_std::own::At::borrow(&self.0)
        }

        /// The data to change.
        fn borrow_mut(&self) -> carnelian_std::own::Changing<'_, T> {
            carnelian_std::own::At::borrow_mut(&self.0)
        }

        /// The position of this object.
        fn trail(&self) -> Option<carnelian_std::own::Trail<'_>> {
            carnelian_std::own::At::trail(&self.0)
        }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Apart for OwnRef<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for OwnRef<T> {
        type Inside = T;

        /// A handle to a new object.
        fn begun(data: T) -> Self { Self::from(data) }

        /// The number of handles.
        fn names(&self) -> usize { carnelian_std::Pointer::names(&self.0) }

        /// Look at the data.
        fn look<R>(&self, with: impl FnOnce(&T) -> R) -> R {
            carnelian_std::Pointer::look(&self.0, with)
        }

        /// Change the data.
        fn change(&self, with: impl FnOnce(&mut T)) {
            carnelian_std::Pointer::change(&self.0, with)
        }
    }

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

    /// Compares two values, of which neither may be NaN.
    pub fn order_any<T: PartialOrd + ?Sized>(left: &T, right: &T, line: u32) -> std::cmp::Ordering {
        match left.partial_cmp(right) {
            Some(order) => order,
            None => panic!("main.crn:{line}: NaN has no order"),
        }
    }

    /// Takes out an item, counted from the end when `at` is negative, or stops and names the line.
    pub fn pop<T>(all: &mut Vec<T>, at: i64, line: u32) -> T {
        let len = all.len() as i64;
        let place = if at < 0 { at + len } else { at };
        if !(0..len).contains(&place) {
            panic!("main.crn:{line}: there is no item {at} in a list of {len}");
        }
        all.remove(place as usize)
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

    /// Reads each key once, in the original order, and keeps it beside the value.
    pub fn sort_by_key<T, K>(
        all: &mut Vec<T>,
        key: impl Fn(&T) -> K,
        order: impl Fn(&K, &K) -> std::cmp::Ordering,
    ) {
        let mut pairs: Vec<_> = all.drain(..).map(|one| (key(&one), one)).collect();
        pairs.sort_by(|a, b| order(&a.0, &b.0));
        all.extend(pairs.into_iter().map(|pair| pair.1));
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

    /// Gives a thing itself, and stops where another name still has it.
    pub fn take_shared<T>(value: Shared<T>, line: u32) -> T {
        match alone(value) {
            Some(inside) => inside,
            None => panic!("main.crn:{line}: this is given away, and something else still has it"),
        }
    }
}
