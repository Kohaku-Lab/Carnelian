// Made by Carnelian from main.crn. Change that file, not this one.

//! Results that look at what a function was given, and copy nothing.

/// Nobody waits.
#[derive(Clone, Debug)]
pub struct Empty {
    pub message: String,
    cause: Option<std::sync::Arc<dyn std::error::Error + std::marker::Send + std::marker::Sync>>,
}

impl Empty {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error + std::marker::Send + std::marker::Sync + 'static) -> Self {
        self.cause = Some(std::sync::Arc::new(cause));
        self
    }
}

impl std::fmt::Display for Empty {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.message.is_empty() { "Empty" } else { &self.message })
    }
}

impl std::error::Error for Empty {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause.as_ref().map(|cause| cause.as_ref() as _)
    }
}

/// Something that waits for its turn.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub tags: crn::Shared<Vec<String>>,
    pub after: Option<String>,
}

pub type EventRef = crn::Ref<Event>;

impl Event {
    pub fn new(name: String, tags: crn::Shared<Vec<String>>, after: Option<String>) -> Self {
        Self { name, tags, after }
    }
}

impl EventRef {
    pub fn new(name: String, tags: crn::Shared<Vec<String>>, after: Option<String>) -> Self {
        Event::new(name, tags, after).into()
    }
}

impl carnelian_std::Apart for Event {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            name: carnelian_std::Apart::apart_in(&self.name, copies),
            tags: carnelian_std::Apart::apart_in(&self.tags, copies),
            after: carnelian_std::Apart::apart_in(&self.after, copies),
        }
    }
}

/// What waits, in its order.
#[derive(Eq, Clone, Debug, PartialEq)]
pub struct Queue {
    pub events: crn::Shared<Vec<EventRef>>,
    pub names: crn::Shared<carnelian_std::Dict<String, EventRef>>,
}

pub type QueueRef = crn::Ref<Queue>;

impl Queue {
    pub fn new(events: crn::Shared<Vec<EventRef>>, names: crn::Shared<carnelian_std::Dict<String, EventRef>>) -> Self {
        Self { events, names }
    }
}

impl QueueRef {
    pub fn new(events: crn::Shared<Vec<EventRef>>, names: crn::Shared<carnelian_std::Dict<String, EventRef>>) -> Self {
        Queue::new(events, names).into()
    }

    /// Those with a tag.
    pub fn waiting(&self, tag: &str) -> crn::Shared<Vec<EventRef>> {
        let t3: Vec<EventRef> = self.borrow().events.borrow().iter().filter(|&one| one.borrow().tags.borrow().iter().any(|entry| entry == tag)).map(|one| one.clone()).collect();
        crn::shared(t3)
    }

    /// What they are called.
    pub fn titles(&self) -> crn::Shared<Vec<String>> {
        let t2: Vec<String> = self.borrow().events.borrow().iter().map(|one| one.borrow().name.clone()).collect();
        crn::shared(t2)
    }

    /// The one whose turn it is.
    pub fn first(&self) -> Option<EventRef> {
        if self.borrow().events.borrow().is_empty() {
            return None;
        }
        Some(crn::item(&*self.borrow().events.borrow(), 0, 34).clone())
    }

    /// What the first one is called.
    pub fn title(&self) -> String {
        let first: Option<EventRef> = self.first();
        if let Some(found) = first.as_ref() {
            let t6: &EventRef = found;
            let t6 = t6.borrow();
            t6.name.clone()
        } else { "nothing".to_owned() }
    }

    /// The one with a name.
    pub fn called(&self, name: &str) -> Option<EventRef> {
        self.borrow().names.borrow().get(name).cloned()
    }

    /// The one at the end.
    pub fn last(&self) -> Result<EventRef, Empty> {
        if self.borrow().events.borrow().is_empty() {
            return Err(Empty::new("nobody waits".to_owned()));
        }
        Ok(crn::item(&*self.borrow().events.borrow(), -1, 49).clone())
    }

    /// Those with one certain tag.
    pub fn urgent(&self) -> crn::Shared<Vec<EventRef>> {
        self.waiting("now")
    }

    /// The one with a name and what comes behind it, before all others.
    pub fn in_turn(&self, first: &str) -> crn::Shared<Vec<EventRef>> {
        let mut found: Vec<EventRef> = Vec::new();
        let mut others: Vec<EventRef> = Vec::new();
        let self_ = self.borrow();
        for (at, one) in (0_i64..).zip(self_.events.borrow().iter()) {
            if one.borrow().name.as_str() == first {
                found.extend_from_slice(crn::slice(&*self_.events.borrow(), at, i64::MAX));
                break;
            }
            crn::insert(&mut others, 0_i64, one.clone());
        }
        drop(self_);
        others.reverse();
        let t29: Vec<i64> = others.iter().map(|one| one.borrow().tags.borrow().len() as i64).collect();
        crn::sort_by_keys(&mut others, t29, std::cmp::Ord::cmp);
        if found.is_empty() {
            return self.borrow().events.clone();
        }
        let t41: Vec<EventRef> = {
            let mut joined = found;
            joined.extend_from_slice(&others);
            joined
        };
        crn::shared(t41)
    }

    /// Every tag once, and the names behind them.
    pub fn tagged(&self) -> crn::Shared<Vec<String>> {
        let mut tags: Vec<String> = Vec::new();
        for event in self.borrow().events.borrow().iter() {
            for tag in event.borrow().tags.borrow().iter().map(String::as_str) {
                if !tags.iter().map(String::as_str).any(|one| one == tag) {
                    tags.push(tag.to_owned());
                }
            }
        }
        tags.extend_from_slice(&*self.titles().borrow());
        let t38: Vec<String> = vec!["end".to_owned()];
        let t39: Vec<String> = {
            let mut joined = tags;
            joined.extend_from_slice(&t38);
            joined
        };
        crn::shared(t39)
    }

    /// Adds one at the end.
    pub fn put(&self, event: &EventRef) {
        let self_ = self.borrow();
        let t2: &crn::Shared<carnelian_std::Dict<String, EventRef>> = &self_.names;
        let event_ = event.borrow();
        let t3: &str = event_.name.as_str();
        t2.borrow_mut().insert(t3.to_owned(), event.clone());
        drop(event_);
        drop(self_);
        let self_ = self.borrow();
        let t4: &crn::Shared<Vec<EventRef>> = &self_.events;
        let t5: Event = carnelian_std::Apart::apart(&*event.borrow());
        t4.borrow_mut().push(EventRef::from(t5));
    }
}

impl carnelian_std::Apart for Queue {
    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {
        Self {
            events: carnelian_std::Apart::apart_in(&self.events, copies),
            names: carnelian_std::Apart::apart_in(&self.names, copies),
        }
    }
}

/// The longer of two texts.
pub fn longer(one: &str, other: &str) -> String {
    (if (one.chars().count() as i64) >= (other.chars().count() as i64) { one } else { other }).to_owned()
}

/// The tags of an event.
pub fn tags_of(events: &crn::Shared<Vec<EventRef>>, name: &str) -> Option<crn::Shared<Vec<String>>> {
    for event in events.borrow().iter() {
        if event.borrow().name.as_str() == name {
            return Some(event.borrow().tags.clone());
        }
    }
    None
}

/// One of several things.
pub fn pick<T: Clone>(items: &crn::Shared<Vec<T>>, at: i64) -> T {
    crn::item(&*items.borrow(), at, 101).clone()
}

/// The first of each row.
pub fn firsts<T: Clone>(rows: &crn::Shared<Vec<crn::Shared<Vec<T>>>>) -> crn::Shared<Vec<T>> {
    let t2: Vec<T> = rows.borrow().iter().map(|row| crn::item(&*row.borrow(), 0, 106).clone()).collect();
    crn::shared(t2)
}

/// A queue with three events.
pub fn filled() -> QueueRef {
    let t1: Vec<EventRef> = Vec::new();
    let t2: carnelian_std::Dict<String, EventRef> = carnelian_std::Dict::new();
    let queue: QueueRef = QueueRef::new(crn::shared(t1), crn::shared(t2));
    queue.put(&EventRef::new("wash".to_owned(), crn::shared(vec!["now".to_owned(), "wet".to_owned()]), None));
    let t12: Vec<String> = vec!["dry".to_owned()];
    let t14: Option<String> = Some("wash".to_owned());
    queue.put(&EventRef::new("dry".to_owned(), crn::shared(t12), t14));
    let t19: Vec<String> = vec!["now".to_owned(), "dry".to_owned()];
    let t21: Option<String> = Some("dry".to_owned());
    queue.put(&EventRef::new("fold".to_owned(), crn::shared(t19), t21));
    queue
}

/// Goes through what is lent, in each of the ways.
pub fn looks() -> Vec<String> {
    let queue: QueueRef = filled();
    let mut out: Vec<String> = queue.waiting("now").borrow().iter().map(|event| event.borrow().name.clone()).collect();
    for (at, title) in (0_i64..).zip(queue.titles().borrow().iter().map(String::as_str)) {
        out.push(format!("{} {}", at, title));
    }
    let urgent: crn::Shared<Vec<EventRef>> = queue.urgent();
    let t35: i64 = urgent.borrow().len() as i64;
    let t36: String = t35.to_string();
    let t40: String = crn::item(&*urgent.borrow(), 1, 129).borrow().name.as_str().to_string();
    let t41: crn::Shared<Vec<String>> = queue.titles();
    let t41 = t41.borrow();
    let t44: String = format!("{} {} {}", t36, t40, crn::item(&*t41, -1, 129));
    drop(t41);
    out.push(t44);
    let t47: String = queue.titles().borrow().join(" ");
    out.push(t47);
    out.push(longer(&queue.title(), "to"));
    let mut t52: Vec<String> = Vec::new();
    for one in urgent.borrow().iter() {
        let t60: &str = "wet";
        if one.borrow().tags.borrow().iter().any(|entry| entry == t60) {
            continue;
        }
        let one = one.borrow();
        t52.push(one.name.clone());
    }
    out.push(t52.join(","));
    let t67: Vec<String> = queue.in_turn("dry").borrow().iter().map(|one| one.borrow().name.clone()).collect();
    out.push(t67.join(" "));
    let t81: i64 = queue.in_turn("no").borrow().len() as i64;
    let t82: String = t81.to_string();
    let t85: String = queue.tagged().borrow().join(",");
    out.push(format!("{} {}", t82, t85));
    out
}

/// Keeps what was lent, while the queue changes.
pub fn keeps() -> Vec<String> {
    let queue: QueueRef = filled();
    let title: String = queue.title();
    let names: crn::Shared<Vec<String>> = queue.titles();
    queue.put(&EventRef::new("iron".to_owned(), crn::shared(vec!["hot".to_owned()]), None));
    let t15: i64 = names.borrow().len() as i64;
    let t16: String = t15.to_string();
    let t18: i64 = queue.titles().borrow().len() as i64;
    let mut out: Vec<String> = vec![title, t16, t18.to_string()];
    if let Some(t25) = &queue.called("dry") {
        let event: &EventRef = t25;
        let event = event.borrow();
        let value = &event.after;
        let t28: bool = value.as_ref().is_some_and(|one| !one.is_empty());
        let t27: &str = if t28 {
            let t29: &str = value.as_ref().unwrap_or_else(|| crn::nothing(150));
            t29
        } else { "at once" };
        out.push(t27.to_owned());
        drop(event);
    } else {
        out.push("gone".to_owned());
    }
    let last: EventRef = crn::stop(queue.last(), 152);
    let last = last.borrow();
    out.push(last.name.clone());
    drop(last);
    let t35: EventRef = crn::stop(filled().last(), 154);
    let t35 = t35.borrow();
    out.push(t35.name.clone());
    drop(t35);
    out
}

/// Chooses the types.
pub fn opens() -> Vec<String> {
    let numbers: crn::Shared<Vec<i64>> = crn::shared(vec![4, 5, 6]);
    let words: crn::Shared<Vec<String>> = crn::shared(vec!["a".to_owned(), "b".to_owned()]);
    let one: i64 = pick(&numbers, 1_i64);
    let word: String = pick(&words, -1_i64);
    let t21: Vec<i64> = vec![1, 2];
    let t23: Vec<i64> = vec![3];
    let rows: crn::Shared<Vec<i64>> = firsts(&crn::shared(vec![crn::shared(t21), crn::shared(t23)]));
    let t27: Vec<String> = vec!["x".to_owned()];
    let t30: Vec<String> = vec!["y".to_owned(), "z".to_owned()];
    let texts: crn::Shared<Vec<String>> = firsts(&crn::shared(vec![crn::shared(t27), crn::shared(t30)]));
    let tags: Option<crn::Shared<Vec<String>>> = tags_of(&filled().borrow().events, "fold");
    let found: String = if let Some(found_) = tags.as_ref() {
        let t40: &crn::Shared<Vec<String>> = found_;
        let t40 = t40.borrow();
        crn::item(&*t40, 0, 166).to_owned()
    } else { "none".to_owned() };
    let t45: String = (crn::int(one) + 1_i64).at(167).to_string();
    let t46: i64 = crn::sum(&*rows.borrow(), 167);
    return vec![t45, word, t46.to_string(), texts.borrow().join(""), found];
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

    /// Puts an item before the one at `at`, counted from the end when it is negative.
    pub fn insert<T>(all: &mut Vec<T>, at: i64, item: T) {
        let len = all.len() as i64;
        let at = if at < 0 { at + len } else { at };
        all.insert(at.clamp(0, len) as usize, item);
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

    /// Stops because the value on this line is empty, zero or False.
    pub fn nothing(line: u32) -> ! {
        panic!("main.crn:{line}: there is nothing here")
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

    /// The value, or a stop that names the line, the error and what caused it.
    pub fn stop<T, E: std::error::Error>(result: Result<T, E>, line: u32) -> T {
        let error = match result {
            Ok(value) => return value,
            Err(error) => error,
        };

        let mut said = error.to_string();
        let mut cause = error.source();
        while let Some(one) = cause {
            said += &format!(": {one}");
            cause = one.source();
        }
        panic!("main.crn:{line}: {said}")
    }

    /// The sum of ints, or a stop that names the line when it does not fit.
    pub fn sum(all: impl IntoIterator<Item = impl std::borrow::Borrow<i64>>, line: u32) -> i64 {
        let sum: i128 = all.into_iter().map(|one| i128::from(*one.borrow())).sum();
        match i64::try_from(sum) {
            Ok(sum) => sum,
            Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }
}
