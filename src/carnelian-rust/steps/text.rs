//! Steps as text, one on each line, to read and to compare.

use crate::program::{Exit, RustCall, RustName};
use crate::source::Span;
use crate::steps::{Body, Does, Kept, Kind, Line, Link, Make, Place, Shape, Slot, Step, Way};

/// The steps of a function. A slot without a name is `t` and its number.
pub fn text(body: &Body) -> String {
    text_with(body, &|_| String::new())
}

/// The same, with something said behind each line, by its number.
pub fn text_with(body: &Body, says: &dyn Fn(usize) -> String) -> String {
    let mut out = Text { body, text: "".into(), depth: 0, says, note: "".into(), margin: None };
    out.lines(&body.lines);
    out.text
}

/// One function body with source lines at the left. Nested bodies get their own listings.
pub(crate) fn numbered(
    body: &Body,
    lines: &[Line],
    width: usize,
    at: &dyn Fn(Span) -> Option<usize>,
) -> String {
    let margin = Some(Margin { at, width, last: None, number: None });
    let says = &|_| String::new();
    let mut out = Text { body, text: String::new(), depth: 0, says, note: String::new(), margin };
    out.lines(lines);
    out.text
}

/// What is written so far.
struct Text<'a> {
    body: &'a Body,
    text: String,
    depth: usize,
    says: &'a dyn Fn(usize) -> String,
    /// What is said behind the next line.
    note: String,
    margin: Option<Margin<'a>>,
}

/// The line number to show at the first step from each source line.
struct Margin<'a> {
    at: &'a dyn Fn(Span) -> Option<usize>,
    width: usize,
    last: Option<usize>,
    number: Option<usize>,
}

impl Text<'_> {
    /// One line.
    fn says(&mut self, line: &str) {
        if let Some(margin) = &mut self.margin {
            let mark = margin.number.take().map(|n| n.to_string()).unwrap_or_default();
            self.text.push_str(&format!("{mark:>width$}   ", width = margin.width));
        }
        self.text.push_str(&"  ".repeat(self.depth));
        self.text.push_str(line);
        self.text.push_str(&std::mem::take(&mut self.note));
        self.text.push('\n');
    }

    /// Lines below a head.
    fn below(&mut self, head: &str, lines: &[Line]) {
        self.says(head);
        self.depth += 1;
        self.lines(lines);
        self.depth -= 1;
    }

    /// Step after step.
    fn lines(&mut self, lines: &[Line]) {
        for line in lines {
            if let Some(margin) = &mut self.margin {
                let n = (margin.at)(line.span);
                margin.number = n.filter(|_| n != margin.last);
                margin.last = n;
            }
            self.note = (self.says)(line.number);
            self.step(&line.step);
        }
    }

    /// One step, with what is in it.
    fn step(&mut self, step: &Step) {
        match step {
            Step::Make { into, what } => self.make(*into, what),
            Step::Name { into, place } => {
                let line = format!("name {} = {}", self.slot(*into), self.place(place));
                self.says(&line);
            }
            Step::Put { place, from } => {
                let line = format!("put {} = {}", self.place(place), self.slot(*from));
                self.says(&line);
            }

            Step::Call { into, does, args } => {
                let line = self.call(*into, does, args);
                self.says(&line);
            }

            Step::Begin => self.says("begin"),
            Step::Suspend(item) => self.says(&format!("yield {}", self.slot(*item))),
            Step::Leave { to, with } => {
                let with = with.map(|with| format!(" with {}", self.slot(with)));
                self.says(&format!("leave {}{}", way(*to), with.unwrap_or_default()));
            }
            Step::Rust(lines) => self.says(&format!("rust, {} lines", lines.len())),
            _ => self.nested(step),
        }
    }

    /// The two possible paths of a test.
    fn choice(&mut self, on: Slot, yes: &[Line], no: &[Line]) {
        if !yes.is_empty() || no.is_empty() {
            self.below(&format!("if {}:", self.slot(on)), yes);
        }
        if !no.is_empty() {
            self.below(&format!("if not {}:", self.slot(on)), no);
        }
    }

    /// A step with lines of its own.
    fn nested(&mut self, step: &Step) {
        match step {
            Step::Try { into, does, args, error, failed } => {
                let line = self.call(*into, does, args);
                self.says(&line);
                self.below(&format!("failed {}:", self.slot(*error)), failed);
            }

            Step::Choose { on, yes, no } => self.choice(*on, yes, no),

            Step::Open { on, shape, parts, no } => {
                let shape = match shape {
                    Shape::Some => "Some".to_owned(),
                    Shape::Variant { of, name } => format!("{of}.{name}"),
                };
                let parts = parts.iter().map(|part| match part {
                    Some(part) => self.slot(*part),
                    None => "_".to_owned(),
                });
                let parts = parts.collect::<Vec<_>>().join(", ");
                self.below(&format!("open {} as {shape}({parts}), or", self.slot(*on)), no);
            }

            Step::Batch { input, work, into, .. } => {
                let head = format!("{} = together for {}:", self.slot(*into), self.slot(*input));
                self.below(&head, work);
            }
            Step::Together(calls) => self.below("together:", calls),

            Step::Loop { way, body } => self.below(&format!("loop {way}:"), body),
            Step::Scope { way, body, closes } => {
                self.below(&format!("scope {way}:"), body);
                if !closes.is_empty() {
                    self.below("at last:", closes);
                }
            }

            Step::Catch { number, body, handlers } => {
                self.below(&format!("try {number}:"), body);
                for one in handlers {
                    let head =
                        format!("except {} in {}:", one.errors.join(", "), self.slot(one.into));
                    self.below(&head, &one.body);
                }
            }
            _ => {}
        }
    }

    /// Something new.
    fn make(&mut self, into: Slot, what: &Make) {
        let made = match what {
            Make::Some(one) => format!("Some({})", self.slot(*one)),
            Make::Tuple(all) => format!("({})", self.slots(all)),
            Make::List(all) => format!("[{}]", self.slots(all)),
            Make::Fixed(all) => format!("fixed [{}]", self.slots(all)),
            Make::Set(all) => format!("set({})", self.slots(all)),
            Make::Dict(entries) => {
                let entry = |(key, value): &(Slot, Slot)| {
                    format!("{}: {}", self.slot(*key), self.slot(*value))
                };
                format!("{{{}}}", entries.iter().map(entry).collect::<Vec<_>>().join(", "))
            }

            Make::Object { class, fields } => format!("{class}({})", self.slots(fields)),
            Make::Variant { of, name, parts } => format!("{of}.{name}({})", self.slots(parts)),

            Make::Closure { params, captures, body, .. } => {
                let mut head = format!("make {} = lambda", self.slot(into));
                if !params.is_empty() {
                    head += &format!(" {}", self.slots(params));
                }
                if !captures.is_empty() {
                    head += &format!(" keeping {}", self.slots(captures));
                }

                if self.margin.is_some() {
                    return self.says(&head);
                }
                return self.below(&format!("{head}:"), body);
            }
            other => format!("{other:?}"),
        };
        self.says(&format!("make {} = {made}", self.slot(into)));
    }

    /// What is done with what.
    fn call(&self, into: Option<Slot>, does: &Does, args: &[Slot]) -> String {
        let does = match does {
            Does::Await(one) => return self.call(into, one, args).replacen("call ", "await ", 1),
            Does::Deferred(one, ..) => {
                return self.call(into, one, args).replacen("call ", "defer ", 1)
            }
            Does::Function { name, .. } => name.clone(),
            Does::Method { class, name, .. } | Does::Static { class, name, .. } => {
                format!("{class}.{name}")
            }

            Does::New { class, .. } => format!("new {class}"),
            Does::Crate(one) => format!("crate {}", crate_name(one)),
            Does::Next { .. } => "Next".to_owned(),
            Does::Value(changes) if changes.is_empty() => "Value".to_owned(),

            Does::Format(pieces) => {
                let pieces = pieces.iter().map(|piece| match piece {
                    Ok(text) => format!("{text:?}"),
                    Err(_) => "_".to_owned(),
                });
                format!("format {}", pieces.collect::<Vec<_>>().join(" "))
            }
            other => format!("{other:?}"),
        };

        let into = into.map(|i| format!("{} = ", self.slot(i))).unwrap_or_default();
        format!("call {into}{does}({})", self.slots(args))
    }

    /// Several slots.
    fn slots(&self, slots: &[Slot]) -> String {
        slots.iter().map(|slot| self.slot(*slot)).collect::<Vec<_>>().join(", ")
    }

    /// The name of a slot, with its number where another one is called the same.
    fn slot(&self, slot: Slot) -> String {
        let kept = &self.body.slots[slot];
        let is_same = |one: &&Kept| one.name == kept.name;

        match (&kept.name, &kept.kind) {
            (Some(name), _) if self.body.slots.iter().filter(is_same).count() > 1 => {
                format!("{name}#{slot}")
            }
            (Some(name), _) => name.clone(),
            (None, Kind::Error(_)) => format!("error{slot}"),
            (None, Kind::Walk) => format!("walk{slot}"),
            (None, _) => format!("t{slot}"),
        }
    }

    /// A slot, and the way into it.
    fn place(&self, place: &Place) -> String {
        let mut text = self.slot(place.root);

        for link in &place.path {
            match link {
                Link::Field(name) => text.push_str(&format!(".{name}")),
                Link::Part(at) => text.push_str(&format!(".{at}")),
                Link::Item(at) | Link::Key(at) => text.push_str(&format!("[{}]", self.slot(*at))),
                Link::Known => text.push('!'),
            }
        }
        text
    }
}

/// Where it goes on.
fn way(to: Way) -> String {
    match to {
        Way::Behind(way) => format!("behind {way}"),
        Way::Again(way) => format!("again {way}"),
        Way::Caller => "to the caller".to_owned(),
        Way::Failed(Exit::Caller) => "failed to the caller".to_owned(),
        Way::Failed(Exit::Try(number)) => format!("failed to try {number}"),
        Way::Cancelled => "cancelled".to_owned(),
        Way::Stop => "stop".to_owned(),
        Way::Never => "never".to_owned(),
    }
}

/// How a program calls something of a crate.
fn crate_name(one: &RustCall) -> String {
    match &one.name {
        RustName::OfFile(call) => format!("{call:?}"),
        _ => one.written().to_owned(),
    }
}
