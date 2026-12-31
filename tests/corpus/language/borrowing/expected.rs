// Made by Carnelian from main.crn. Change that file, not this one.

#[allow(unused_imports)]
use carnelian_std::own::At as _;

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Member {
    pub name: String,
    pub age: i64,
}

pub type MemberRef = crn::Ref<Member>;

impl Member {
    pub fn new(name: String, age: i64) -> Self {
        Self { name, age }
    }
}

impl MemberRef {
    pub fn new(name: String, age: i64) -> Self {
        Member::new(name, age).into()
    }
}

impl carnelian_std::Apart for Member {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            name: carnelian_std::Apart::apart_in(&self.name, copies),
            age: carnelian_std::Apart::apart_in(&self.age, copies),
        }
    }
}

#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Team {
    pub members: Vec<MemberRef>,
}

pub type TeamRef = crn::OwnRef<Team>;

impl Team {
    pub fn new(members: Vec<MemberRef>) -> Self {
        Self { members }
    }
}

impl TeamRef {
    pub fn new(members: Vec<MemberRef>) -> Self {
        Team::new(members).into()
    }
}

impl carnelian_std::Apart for Team {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            members: carnelian_std::Apart::apart_in(&self.members, copies),
        }
    }
}

pub fn source_changes() -> crn::Shared<Vec<i64>> {
    let t5: Vec<i64> = vec![2];
    let t7: Vec<i64> = vec![1];
    let mut rows: Vec<crn::Shared<Vec<i64>>> = vec![crn::shared(t5), crn::shared(t7)];
    let before: Vec<crn::Shared<Vec<i64>>> = rows.to_vec();
    let t19: Vec<i64> = rows.iter().map(|row| {
        *crn::item(&*row.borrow(), 0, 13)
    }).collect();
    crn::sort_by_keys(&mut rows, t19, std::cmp::Ord::cmp);
    crn::item(&before, 0, 14).clone()
}

pub fn source_is_replaced() -> Vec<i64> {
    let t4: Vec<i64> = vec![2];
    let t6: Vec<i64> = vec![1];
    let mut rows: Vec<crn::Shared<Vec<i64>>> = vec![crn::shared(t4), crn::shared(t6)];
    let before: Vec<crn::Shared<Vec<i64>>> = rows.to_vec();
    rows = vec![crn::shared(vec![3])];
    return vec![*crn::item(&*crn::item(&before, 0, 21).borrow(), 0, 21), *crn::item(&*crn::item(&rows, 0, 21).borrow(), 0, 21)];
}

pub fn size(members: &dyn carnelian_std::own::At<Vec<MemberRef>>) -> i64 {
    members.borrow().len() as i64
}

pub fn passed(team: &TeamRef) -> i64 {
    let members: crn::Shared<Vec<MemberRef>> = crn::shared(Vec::new());
    for m in team.borrow().members.iter() {
        members.borrow_mut().push(m.clone());
    }
    let t13: i64 = size(&members);
    let t14: crn::Shared<Vec<MemberRef>> = crn::shared(Vec::new());
    for m in members.borrow().iter() {
        t14.borrow_mut().push(m.clone());
    }
    (crn::int(t13) + size(&t14)).at(30)
}

pub fn nested(teams: &[TeamRef]) -> Vec<Vec<String>> {
    teams.iter().map(|t| {
        let t11: Vec<String> = t.borrow().members.iter().map(|m| m.borrow().name.clone()).collect();
        t11
    }).collect()
}

pub fn part_of_a_view(team: &TeamRef) -> Vec<String> {
    let mut members: Vec<MemberRef> = team.borrow().members.to_vec();
    let names: Vec<String> = crn::slice(&members, 1, i64::MAX).iter().map(|m| m.borrow().name.clone()).collect();
    crn::sort_by_key(&mut members, |m| m.borrow().age, std::cmp::Ord::cmp);
    names
}

pub fn taken_names(out: &[i64], b: i64) -> Vec<i64> {
    let a: i64 = 2;
    let mut own: Vec<i64> = out.to_vec();
    let t17: Vec<i64> = own.iter().copied().map(|out| (crn::int((crn::int(out) * a).at(47)) - b).at(47)).collect();
    crn::sort_by_keys(&mut own, t17, std::cmp::Ord::cmp);
    own.iter().copied().map(|x| (crn::int(x) + a).at(48)).collect()
}

pub fn used_twice(name: &str) -> Vec<MemberRef> {
    let first: Member = Member::new(name.to_owned(), 1_i64);
    let t4: Member = carnelian_std::Apart::apart(&first);
    let t6: Member = Member::new(name.to_owned(), first.age);
    vec![MemberRef::from(first), MemberRef::from(t4), MemberRef::from(t6)]
}

mod crn {
    /// One object that several names hold.
    pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;

    /// Makes an object that several names can hold.
    pub fn shared<T>(value: T) -> Shared<T> {
        std::rc::Rc::new(std::cell::RefCell::new(value))
    }

    /// Gives the place of an object, which no other one has meanwhile.
    pub fn place<T>(one: &Shared<T>) -> *const () {
        std::rc::Rc::as_ptr(one).cast()
    }

    pub use carnelian_std::own::plain as own;

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct Ref<T>(pub(super) Shared<T>);

    impl<T> Clone for Ref<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for Ref<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            place(&self.0) == place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for Ref<T> {
        type Target = Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for Ref<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for Ref<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Apart for Ref<T> {
        const GOES_ROUND: bool = T::GOES_ROUND;

        /// A handle to the copy, which other handles may have by now.
        fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self { copies.pointer(self) }
    }

    impl<T: carnelian_std::Apart> carnelian_std::Pointer for Ref<T> {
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
}
