// Made by Carnelian from main.crn. Change that file, not this one.

//! Results that look at what a function was given, and copy nothing.

/// Nobody waits.
#[derive(Debug)]
pub struct Empty {
    pub message: String,
    cause: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl Empty {
    pub fn new(message: String) -> Self {
        Self { message, cause: None }
    }

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.cause = Some(cause.into());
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub tags: Vec<String>,
    pub after: Option<String>,
}

impl Event {
    pub fn new(name: String, tags: Vec<String>, after: Option<String>) -> Self {
        Self { name, tags, after }
    }
}

/// What waits, in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queue {
    pub events: Vec<Event>,
    pub names: carnelian_std::Dict<String, Event>,
}

impl Queue {
    pub fn new(events: Vec<Event>, names: carnelian_std::Dict<String, Event>) -> Self {
        Self { events, names }
    }

    /// Those with a tag.
    pub fn waiting(&self, tag: &str) -> Vec<&Event> {
        let mut out = Vec::new();
        for one in &self.events {
            if one.tags.iter().any(|one_| one_ == tag) {
                out.push(one);
            }
        }
        out
    }

    /// What they are called.
    pub fn titles(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for one in &self.events {
            out.push(one.name.as_str());
        }
        out
    }

    /// The one whose turn it is.
    pub fn first(&self) -> Option<&Event> {
        if self.events.is_empty() {
            return None;
        }
        Some(crn::item(&self.events, 0, 34))
    }

    /// What the first one is called.
    pub fn title(&self) -> &str {
        let first = self.first();
        if first.is_none() { "nothing" } else { first.unwrap().name.as_str() }
    }

    /// The one with a name.
    pub fn called(&self, name: &str) -> Option<&Event> {
        self.names.get(name)
    }

    /// The one at the end.
    pub fn last(&self) -> Result<&Event, Empty> {
        if self.events.is_empty() {
            return Err(Empty::new("nobody waits".to_owned()));
        }
        Ok(crn::item(&self.events, -1, 49))
    }

    /// Those with one certain tag.
    pub fn urgent(&self) -> Vec<&Event> {
        self.waiting("now")
    }

    /// The one with a name and what comes behind it, before all others.
    pub fn in_turn(&self, first: &str) -> Vec<&Event> {
        let mut found = Vec::new();
        let mut others = Vec::new();
        for (at, one) in (0_i64..).zip(self.events.iter()) {
            if one.name == first {
                found.extend(crn::slice(&self.events, at, i64::MAX).iter());
                break;
            }
            crn::insert(&mut others, 0, one);
        }
        others.reverse();
        others.sort_by(|&a, &b| (a.tags.len() as i64).cmp(&(b.tags.len() as i64)));
        if found.is_empty() {
            return self.events.iter().collect::<Vec<_>>();
        }
        found.extend(others);
        found
    }

    /// Every tag once, and the names behind them.
    pub fn tagged(&self) -> Vec<&str> {
        let mut tags = Vec::new();
        for event in &self.events {
            for tag in &event.tags {
                if !(&tags).iter().any(|&one| one == tag.as_str()) {
                    tags.push(tag.as_str());
                }
            }
        }
        tags.extend(self.titles());
        tags.extend(vec!["end"]);
        tags
    }

    /// Adds one at the end.
    pub fn put(&mut self, event: &Event) {
        self.names.insert(event.name.clone(), event.clone());
        self.events.push(event.clone());
    }
}

/// The longer of two texts.
pub fn longer<'a>(one: &'a str, other: &'a str) -> &'a str {
    if (one.chars().count() as i64) >= other.chars().count() as i64 { one } else { other }
}

/// The tags of an event.
pub fn tags_of<'a>(events: &'a [Event], name: &str) -> Option<&'a [String]> {
    for event in events {
        if event.name == name {
            return Some(event.tags.as_slice());
        }
    }
    None
}

/// One of several things.
pub fn pick<T: Clone>(items: &[T], at: i64) -> &T {
    crn::item(items, at, 101)
}

/// The first of each row.
pub fn firsts<T: Clone>(rows: &[Vec<T>]) -> Vec<&T> {
    let mut out = Vec::new();
    for row in rows {
        out.push(crn::item(row, 0, 106));
    }
    out
}

/// A queue with three events.
pub fn filled() -> Queue {
    let mut queue = Queue::new(Vec::<Event>::new(), carnelian_std::Dict::<String, Event>::new());
    queue.put(&Event::new("wash".to_owned(), vec!["now".to_owned(), "wet".to_owned()], None));
    queue.put(&Event::new("dry".to_owned(), vec!["dry".to_owned()], Some("wash".to_owned())));
    queue.put(&Event::new("fold".to_owned(), vec!["now".to_owned(), "dry".to_owned()], Some("dry".to_owned())));
    queue
}

/// Goes through what is lent, in each of the ways.
pub fn looks() -> Vec<String> {
    let queue = filled();
    let mut out = Vec::<String>::new();
    for event in queue.waiting("now") {
        out.push(event.name.clone());
    }
    for (at, title) in (0_i64..).zip(queue.titles().into_iter()) {
        out.push(format!("{at} {title}"));
    }
    let urgent = queue.urgent();
    out.push(format!("{} {} {}", urgent.len() as i64, (*crn::item(&urgent, 1, 129)).name, *crn::item(&queue.titles(), -1, 129)));
    out.push(queue.titles().join(" "));
    out.push(longer(queue.title(), "to").to_owned());
    out.push({
        let mut joined = String::new();
        let mut first = true;
        for &one in &urgent {
            if !one.tags.iter().any(|one_| one_ == "wet") {
                if !first {
                    joined.push_str(",");
                }
                first = false;
                joined.push_str(&one.name);
            }
        }
        joined
    });
    out.push({
        let mut joined = String::new();
        let mut first = true;
        for one in queue.in_turn("dry") {
            if !first {
                joined.push_str(" ");
            }
            first = false;
            joined.push_str(&one.name);
        }
        joined
    });
    out.push(format!("{} {}", queue.in_turn("no").len() as i64, queue.tagged().join(",")));
    out
}

/// Keeps what was lent, while the queue changes.
pub fn keeps() -> Vec<String> {
    let mut queue = filled();
    let title = queue.title().to_owned();
    let names = queue.titles().into_iter().map(str::to_owned).collect::<Vec<String>>();
    queue.put(&Event::new("iron".to_owned(), vec!["hot".to_owned()], None));
    let mut out = vec![title, (names.len() as i64).to_string(), (queue.titles().len() as i64).to_string()];
    match queue.called("dry") {
        None => {
            out.push("gone".to_owned());
        }
        Some(event) => {
            out.push({
                let value = event.after.clone();
                if value.as_deref().is_some_and(|one| !one.is_empty()) { value.unwrap() } else { "at once".to_owned() }
            });
        }
    }
    let last = crn::stop(queue.last(), 152).clone();
    out.push(last.name.clone());
    out.push(crn::stop(filled().last(), 154).name.clone());
    out
}

/// Chooses the types.
pub fn opens() -> Vec<String> {
    let numbers = vec![4, 5, 6];
    let words = vec!["a".to_owned(), "b".to_owned()];
    let one = *pick::<i64>(&numbers, 1);
    let word = pick(&words, -1).clone();
    let rows = firsts::<i64>(&vec![vec![1, 2], vec![3]]).into_iter().copied().collect::<Vec<i64>>();
    let texts = firsts(&vec![vec!["x".to_owned()], vec!["y".to_owned(), "z".to_owned()]]).into_iter().cloned().collect::<Vec<String>>();
    let tags = tags_of(&filled().events, "fold").map(<[_]>::to_vec);
    let found = if tags.is_none() { "none".to_owned() } else { crn::item(tags.as_deref().unwrap(), 0, 166).clone() };
    vec![(crn::int(one) + 1).at(167).to_string(), word, crn::sum(&rows, 167).to_string(), texts.join(""), found]
}

mod crn {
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

    /// The items from `from` up to `to`, each counted from the end when it is negative.
    pub fn slice<T>(all: &[T], from: i64, to: i64) -> &[T] {
        let len = all.len() as i64;
        let place = |at: i64| {
            let at = if at < 0 { at + len } else { at };
            at.clamp(0, len) as usize
        };

        all.get(place(from)..place(to)).unwrap_or(&[])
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
    pub fn sum(all: &[i64], line: u32) -> i64 {
        let sum: i128 = all.iter().map(|one| i128::from(*one)).sum();
        match i64::try_from(sum) {
            Ok(sum) => sum,
            Err(_) => panic!("main.crn:{line}: the result does not fit into int"),
        }
    }
}
